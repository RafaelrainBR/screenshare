//! Media health, so a drop in quality explains itself without anyone describing it: the 3 s
//! `screenQuality` windows become, per link and direction, a `media_health` log every minute and a
//! `stall` log with the last 30 s when a watched screen stops. The web's services/MediaHealth.kt
//! does the same with the same names. Numbers only: never a name, room, address or window title;
//! `link` is a hash of the two socket ids, so the sharer's and the viewer's logs line up.
use serde_json::Value;
use std::collections::{HashMap, VecDeque};

/// 20 windows of 3 s: one report a minute.
pub const REPORT_WINDOWS: u32 = 20;
const TIMELINE: usize = 10;
// A screen that moved at 8 fps or more and then shows under 1 stopped; a stall reports once a minute.
const MOVING_FPS: f64 = 8.0;
const STOPPED_FPS: f64 = 1.0;
const STALL_COOLDOWN: u32 = 20;
// A link that lasted less than this says nothing worth a log when it goes.
const MIN_FLUSH_WINDOWS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Send,
    Receive,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Receive => "receive",
        }
    }
}

/// One direction of one link at one moment, as quality::samples reports it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub at_ms: f64,
    /// Encoded (send) or decoded (receive).
    pub frames: f64,
    pub bytes: f64,
    pub packets: f64,
    pub lost: f64,
    pub dropped: f64,
    pub freezes: f64,
    pub freeze_seconds: f64,
    pub cpu_seconds: f64,
    pub bandwidth_seconds: f64,
    pub work_seconds: f64,
    pub nack: f64,
    pub pli: f64,
    /// Frames captured (send) or taken by the window to draw (receive), when the caller counts them.
    pub captured: Option<f64>,
    pub width: f64,
    pub height: f64,
    pub jitter_ms: f64,
    pub rtt_ms: Option<f64>,
    pub available_kbps: Option<f64>,
    pub route: Option<String>,
    pub codec: Option<String>,
}

impl Reading {
    /// `side` is a peer's "send" object or one entry of its "receive" list; `link` is its "link".
    pub fn parse(side: Side, value: &Value, link: &Value, at_ms: f64) -> Option<Self> {
        let number = |key: &str| value.get(key).and_then(Value::as_f64);
        let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).filter(|text| !text.is_empty()).map(str::to_owned);
        let mut reading = Self {
            at_ms,
            bytes: number(if side == Side::Send { "bytesSent" } else { "bytesReceived" })?,
            width: number("width").unwrap_or(0.0),
            height: number("height").unwrap_or(0.0),
            nack: number("nack").unwrap_or(0.0),
            pli: number("pli").unwrap_or(0.0),
            rtt_ms: link.get("rtt").and_then(Value::as_f64).filter(|rtt| *rtt > 0.0).map(|rtt| rtt * 1000.0),
            available_kbps: link.get("available").and_then(Value::as_f64).filter(|bps| *bps > 0.0).map(|bps| bps / 1000.0),
            route: text(link, "route"),
            ..Self::default()
        };
        match side {
            Side::Send => {
                reading.frames = number("framesEncoded")?;
                reading.cpu_seconds = number("cpu").unwrap_or(0.0);
                reading.bandwidth_seconds = number("bandwidth").unwrap_or(0.0);
                reading.work_seconds = number("encodeTime").unwrap_or(0.0);
                reading.captured = number("captured");
                reading.codec = text(value, "encoder");
            }
            Side::Receive => {
                reading.frames = number("framesDecoded")?;
                reading.packets = number("packetsReceived").unwrap_or(0.0);
                reading.lost = number("packetsLost").unwrap_or(0.0);
                reading.dropped = number("framesDropped").unwrap_or(0.0);
                reading.freezes = number("freezeCount").unwrap_or(0.0);
                reading.freeze_seconds = number("freezeDuration").unwrap_or(0.0);
                reading.work_seconds = number("decodeTime").unwrap_or(0.0);
                reading.jitter_ms = number("jitter").unwrap_or(0.0) * 1000.0;
                reading.codec = text(value, "decoder");
            }
        }
        Some(reading)
    }
}

/// What happened between two readings.
#[derive(Clone, Debug, Default, PartialEq)]
struct Window {
    seconds: f64,
    frames: f64,
    bytes: f64,
    packets: f64,
    lost: f64,
    dropped: f64,
    freezes: f64,
    freeze_seconds: f64,
    cpu_seconds: f64,
    bandwidth_seconds: f64,
    work_seconds: f64,
    nack: f64,
    pli: f64,
    captured: Option<f64>,
    rtt_ms: Option<f64>,
}

impl Window {
    /// None when a counter went back: a new stream behind the same key starts over.
    fn between(before: &Reading, now: &Reading) -> Option<Self> {
        let seconds = (now.at_ms - before.at_ms) / 1000.0;
        let delta = |a: f64, b: f64| (b - a >= 0.0).then_some(b - a);
        if seconds <= 0.0 {
            return None;
        }
        Some(Self {
            seconds,
            frames: delta(before.frames, now.frames)?,
            bytes: delta(before.bytes, now.bytes)?,
            packets: delta(before.packets, now.packets)?,
            // Duplicates make packetsLost go down.
            lost: (now.lost - before.lost).max(0.0),
            dropped: delta(before.dropped, now.dropped)?,
            freezes: delta(before.freezes, now.freezes)?,
            freeze_seconds: delta(before.freeze_seconds, now.freeze_seconds)?,
            cpu_seconds: delta(before.cpu_seconds, now.cpu_seconds)?,
            bandwidth_seconds: delta(before.bandwidth_seconds, now.bandwidth_seconds)?,
            work_seconds: delta(before.work_seconds, now.work_seconds)?,
            nack: delta(before.nack, now.nack)?,
            pli: delta(before.pli, now.pli)?,
            captured: before.captured.zip(now.captured).and_then(|(a, b)| delta(a, b)),
            rtt_ms: now.rtt_ms,
        })
    }

    fn fps(&self) -> f64 {
        self.frames / self.seconds
    }

    fn kbps(&self) -> f64 {
        self.bytes * 8.0 / 1000.0 / self.seconds
    }

    fn loss_pct(&self) -> f64 {
        let total = self.packets + self.lost;
        if total > 0.0 { self.lost / total * 100.0 } else { 0.0 }
    }

    /// Why a watched screen stopped, as far as the viewer sees; None when nothing arrived and
    /// nothing was lost or asked again, which is how a still screen looks too.
    fn stall_hint(&self) -> Option<&'static str> {
        if self.lost > 0.0 {
            Some("loss")
        } else if self.packets > 0.0 && self.pli > 0.0 {
            Some("keyframe")
        } else if self.packets > 0.0 && self.dropped > 0.0 {
            Some("decode")
        } else if self.packets > 0.0 {
            Some("frames_late")
        } else if self.nack > 0.0 || self.pli > 0.0 {
            Some("no_packets")
        } else {
            None
        }
    }
}

/// One direction of one link: its last reading, the windows since its last report and its timeline.
#[derive(Debug)]
struct Track {
    last: Reading,
    windows: Vec<Window>,
    timeline: VecDeque<Window>,
    since_stall: u32,
}

/// A log to send: its name and attributes, numbers as numbers.
#[derive(Debug, PartialEq)]
pub struct Log {
    pub name: &'static str,
    pub attributes: Vec<(&'static str, Value)>,
}

impl Log {
    pub fn send(&self) {
        crate::metrics::send_values(self.name, &self.attributes);
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.attributes.iter().find(|(name, _)| *name == key).map(|(_, value)| value)
    }
}

#[derive(Debug, Default)]
pub struct Health {
    tracks: HashMap<(String, Side, String), Track>,
    cpu: SystemCpu,
}

impl Health {
    /// One `screenQuality` round: `readings` holds (peer, side, stream key, reading) for every
    /// direction measured now; `viewers` is how many peers receive our screen.
    pub fn observe(&mut self, own_id: &str, readings: Vec<(String, Side, String, Reading)>, viewers: usize) -> Vec<Log> {
        let mut logs = Vec::new();
        let seen: Vec<_> = readings.iter().map(|(peer, side, stream, _)| (peer.clone(), *side, stream.clone())).collect();
        for (peer, side, stream, reading) in readings {
            let link = link_id(own_id, &peer);
            let key = (peer, side, stream);
            let Some(track) = self.tracks.get_mut(&key) else {
                self.tracks.insert(key, Track { last: reading, windows: Vec::new(), timeline: VecDeque::new(), since_stall: STALL_COOLDOWN });
                continue;
            };
            let Some(window) = Window::between(&track.last, &reading) else {
                *track = Track { last: reading, windows: Vec::new(), timeline: VecDeque::new(), since_stall: STALL_COOLDOWN };
                continue;
            };
            track.since_stall = track.since_stall.saturating_add(1);
            if side == Side::Receive && track.since_stall >= STALL_COOLDOWN {
                let moving = track.timeline.len() >= 2 && track.timeline.iter().rev().take(2).all(|window| window.fps() >= MOVING_FPS);
                if let Some(hint) = window.stall_hint().filter(|_| moving && window.fps() < STOPPED_FPS) {
                    track.since_stall = 0;
                    let mut timeline = track.timeline.clone();
                    timeline.push_back(window.clone());
                    logs.push(stall(&link, hint, &timeline, &reading));
                }
            }
            track.timeline.push_back(window.clone());
            if track.timeline.len() > TIMELINE {
                track.timeline.pop_front();
            }
            track.windows.push(window);
            track.last = reading;
            if track.windows.len() as u32 >= REPORT_WINDOWS {
                let cpu = if side == Side::Send { self.cpu.load() } else { None };
                logs.push(report(&link, side, &track.windows, &track.last, viewers, cpu));
                track.windows.clear();
            }
        }
        // A link that went (a peer left, a share ended) reports what it had left.
        let gone: Vec<_> = self.tracks.keys().filter(|key| !seen.contains(key)).cloned().collect();
        for key in gone {
            let track = self.tracks.remove(&key).expect("listed above");
            if track.windows.len() as u32 >= MIN_FLUSH_WINDOWS {
                logs.push(report(&link_id(own_id, &key.0), key.1, &track.windows, &track.last, viewers, None));
            }
        }
        logs
    }
}

/// The same 12 hex digits on both ends of a link: FNV-1a over the two socket ids, sorted.
pub fn link_id(a: &str, b: &str) -> String {
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in first.bytes().chain(std::iter::once(b'|')).chain(second.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")[..12].to_owned()
}

fn round(value: f64) -> Value {
    Value::from((value * 10.0).round() / 10.0)
}

fn report(link: &str, side: Side, windows: &[Window], last: &Reading, viewers: usize, cpu: Option<f64>) -> Log {
    let seconds: f64 = windows.iter().map(|window| window.seconds).sum();
    let sum = |field: fn(&Window) -> f64| windows.iter().map(field).sum::<f64>();
    let frames = sum(|window| window.frames);
    let fps: Vec<f64> = windows.iter().map(Window::fps).collect();
    let mut sorted = fps.clone();
    sorted.sort_by(f64::total_cmp);
    let packets = sum(|window| window.packets);
    let lost = sum(|window| window.lost);
    let rtts: Vec<f64> = windows.iter().filter_map(|window| window.rtt_ms).collect();
    let mut attributes = vec![
        ("side", Value::from(side.name())),
        ("link", Value::from(link)),
        ("seconds", round(seconds)),
        ("fps", round(frames / seconds)),
        ("fps_min", round(sorted[0])),
        // The 10th percentile: the bad stretches a mean hides.
        ("fps_p10", round(sorted[sorted.len() / 10])),
        ("kbps", round(sum(|window| window.bytes) * 8.0 / 1000.0 / seconds)),
        ("height", Value::from(last.height)),
        ("width", Value::from(last.width)),
        ("nack", Value::from(sum(|window| window.nack))),
        ("pli", Value::from(sum(|window| window.pli))),
        // Milliseconds of encoding or decoding per frame: the GPU or CPU at its limit.
        ("work_ms", round(if frames > 0.0 { sum(|window| window.work_seconds) * 1000.0 / frames } else { 0.0 })),
    ];
    if let Some(rtt) = rtts.iter().copied().reduce(f64::max) {
        attributes.push(("rtt_ms", round(rtts.iter().sum::<f64>() / rtts.len() as f64)));
        attributes.push(("rtt_max_ms", round(rtt)));
    }
    if let Some(route) = &last.route {
        attributes.push(("route", Value::from(route.as_str())));
    }
    if let Some(codec) = &last.codec {
        attributes.push(("codec", Value::from(codec.as_str())));
    }
    match side {
        Side::Send => {
            attributes.push(("cpu_limited_pct", round(sum(|window| window.cpu_seconds) / seconds * 100.0)));
            attributes.push(("bandwidth_limited_pct", round(sum(|window| window.bandwidth_seconds) / seconds * 100.0)));
            attributes.push(("viewers", Value::from(viewers)));
            if let Some(kbps) = last.available_kbps {
                attributes.push(("available_kbps", round(kbps)));
            }
            let captured: Option<f64> = windows.iter().map(|window| window.captured).sum();
            if let Some(captured) = captured {
                attributes.push(("capture_fps", round(captured / seconds)));
            }
            if let Some(cpu) = cpu {
                attributes.push(("system_cpu_pct", round(cpu)));
            }
        }
        Side::Receive => {
            attributes.push(("loss_pct", round(if packets + lost > 0.0 { lost / (packets + lost) * 100.0 } else { 0.0 })));
            attributes.push(("dropped", Value::from(sum(|window| window.dropped))));
            attributes.push(("freezes", Value::from(sum(|window| window.freezes))));
            attributes.push(("freeze_seconds", round(sum(|window| window.freeze_seconds))));
            attributes.push(("jitter_ms", round(last.jitter_ms)));
            // Frames the window took to draw: decoded fine but few drawn means our own window stalled.
            let drawn: Option<f64> = windows.iter().map(|window| window.captured).sum();
            if let Some(drawn) = drawn {
                attributes.push(("ui_fps", round(drawn / seconds)));
            }
        }
    }
    Log { name: "media_health", attributes }
}

fn stall(link: &str, hint: &str, timeline: &VecDeque<Window>, now: &Reading) -> Log {
    let series = |value: fn(&Window) -> f64| timeline.iter().map(|window| format!("{}", value(window).round())).collect::<Vec<_>>().join(",");
    let mut attributes = vec![
        ("side", Value::from("receive")),
        ("link", Value::from(link)),
        ("hint", Value::from(hint)),
        // Oldest first, one value per 3 s window.
        ("fps_series", Value::from(series(Window::fps))),
        ("kbps_series", Value::from(series(Window::kbps))),
        ("loss_series", Value::from(series(Window::loss_pct))),
        ("rtt_series", Value::from(series(|window| window.rtt_ms.unwrap_or(0.0)))),
        ("height", Value::from(now.height)),
        ("jitter_ms", round(now.jitter_ms)),
    ];
    if let Some(route) = &now.route {
        attributes.push(("route", Value::from(route.as_str())));
    }
    if let Some(codec) = &now.codec {
        attributes.push(("codec", Value::from(codec.as_str())));
    }
    Log { name: "stall", attributes }
}

/// The whole machine's CPU use since the last call, in percent (Windows only).
#[derive(Debug, Default)]
struct SystemCpu {
    last: Option<(u64, u64)>,
}

impl SystemCpu {
    #[cfg(windows)]
    fn load(&mut self) -> Option<f64> {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::GetSystemTimes;
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        let ticks = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        // Kernel time includes the idle time.
        let now = (ticks(idle), ticks(kernel) + ticks(user));
        let before = self.last.replace(now)?;
        let total = now.1.checked_sub(before.1).filter(|total| *total > 0)?;
        let idle = now.0.saturating_sub(before.0);
        Some((1.0 - idle as f64 / total as f64).clamp(0.0, 1.0) * 100.0)
    }

    #[cfg(not(windows))]
    fn load(&mut self) -> Option<f64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn receive(at_ms: f64, frames: f64, packets: f64, lost: f64) -> Reading {
        Reading { at_ms, frames, packets, lost, bytes: packets * 1_000.0, rtt_ms: Some(40.0), height: 1080.0, ..Reading::default() }
    }

    fn feed(health: &mut Health, readings: impl IntoIterator<Item = Reading>) -> Vec<Log> {
        readings.into_iter().flat_map(|reading| health.observe("me", vec![("peer".into(), Side::Receive, "t".into(), reading)], 1)).collect()
    }

    #[test]
    fn both_ends_of_a_link_get_the_same_id() {
        assert_eq!(link_id("abc", "xyz"), link_id("xyz", "abc"));
        assert_ne!(link_id("abc", "xyz"), link_id("abc", "xyw"));
        assert_eq!(link_id("abc", "xyz").len(), 12);
        // Pinned: the web's MediaHealth.kt computes the same value.
        assert_eq!(link_id("socket-a", "socket-b"), "1617ad6c6567");
    }

    #[test]
    fn a_minute_of_windows_makes_one_report() {
        let mut health = Health::default();
        let logs = feed(&mut health, (0..=20).map(|i| receive(i as f64 * 3_000.0, i as f64 * 90.0, i as f64 * 300.0, i as f64 * 3.0)));
        assert_eq!(logs.len(), 1);
        let report = &logs[0];
        assert_eq!(report.name, "media_health");
        assert_eq!(report.get("fps"), Some(&json!(30.0)));
        assert_eq!(report.get("seconds"), Some(&json!(60.0)));
        assert_eq!(report.get("loss_pct"), Some(&json!(1.0)));
        assert_eq!(report.get("rtt_ms"), Some(&json!(40.0)));
        assert_eq!(report.get("side"), Some(&json!("receive")));
    }

    #[test]
    fn a_moving_screen_that_stops_with_loss_reports_a_stall_once() {
        let mut health = Health::default();
        let mut readings: Vec<Reading> = (0..4).map(|i| receive(i as f64 * 3_000.0, i as f64 * 90.0, i as f64 * 300.0, 0.0)).collect();
        // Frames stop while packets go missing, twice in a row: one stall, not two.
        readings.push(receive(12_000.0, 270.0, 920.0, 40.0));
        readings.push(receive(15_000.0, 270.0, 940.0, 80.0));
        let logs = feed(&mut health, readings);
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].name, "stall");
        assert_eq!(logs[0].get("hint"), Some(&json!("loss")));
        assert_eq!(logs[0].get("fps_series"), Some(&json!("30,30,30,0")));
    }

    #[test]
    fn a_still_screen_is_not_a_stall() {
        let mut health = Health::default();
        let mut readings: Vec<Reading> = (0..4).map(|i| receive(i as f64 * 3_000.0, i as f64 * 90.0, i as f64 * 300.0, 0.0)).collect();
        readings.push(receive(12_000.0, 270.0, 900.0, 0.0));
        assert!(feed(&mut health, readings).is_empty());
    }

    #[test]
    fn a_counter_that_goes_back_starts_over_and_a_link_that_goes_flushes() {
        let mut health = Health::default();
        let mut readings: Vec<Reading> = (0..8).map(|i| receive(i as f64 * 3_000.0, i as f64 * 90.0, i as f64 * 300.0, 0.0)).collect();
        readings.push(receive(24_000.0, 10.0, 10.0, 0.0));
        assert!(feed(&mut health, readings).is_empty());
        // The restart dropped the 7 windows before it; 6 new ones are enough to flush.
        assert!(feed(&mut health, (1..=6).map(|i| receive(24_000.0 + i as f64 * 3_000.0, 10.0 + i as f64 * 90.0, 10.0 + i as f64 * 300.0, 0.0))).is_empty());
        let logs = health.observe("me", Vec::new(), 0);
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].get("seconds"), Some(&json!(18.0)));
    }

    #[test]
    fn readings_parse_from_screen_quality() {
        let link = json!({"rtt": 0.05, "available": 2_500_000.0, "route": "relay"});
        let send = json!({"cpu": 1.5, "bandwidth": 0.0, "encoder": "NVENC", "framesEncoded": 900, "bytesSent": 1_000_000, "width": 1920, "height": 1080, "encodeTime": 4.5, "nack": 2, "pli": 1, "captured": 905});
        let reading = Reading::parse(Side::Send, &send, &link, 1.0).unwrap();
        assert_eq!((reading.frames, reading.captured, reading.rtt_ms, reading.available_kbps), (900.0, Some(905.0), Some(50.0), Some(2_500.0)));
        assert_eq!((reading.route.as_deref(), reading.codec.as_deref()), (Some("relay"), Some("NVENC")));
        let inbound = json!({"track": "t", "packetsReceived": 10, "packetsLost": 1, "framesDecoded": 5, "framesDropped": 0, "bytesReceived": 100, "jitter": 0.012, "decoder": ""});
        let reading = Reading::parse(Side::Receive, &inbound, &Value::Null, 1.0).unwrap();
        assert_eq!((reading.jitter_ms, reading.codec, reading.route), (12.0, None, None));
        // Before this version the engine sent no byte counters.
        assert!(Reading::parse(Side::Receive, &json!({"framesDecoded": 1}), &Value::Null, 1.0).is_none());
    }
}
