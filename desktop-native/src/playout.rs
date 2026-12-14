//! Remote audio that arrives and is never played. libwebrtc ignores the result of the platform
//! ADM's InitPlayout/StartPlayout (a device that rejects the format, one held by another app, one
//! that went away), so the room stays silent while every stat looks healthy. The tell is in the
//! inbound stats: totalAudioEnergy only grows when the audio is pulled out to be played (the
//! speakers, or the fork's synthetic ADM while the room sound is off), so audible bytes with no
//! new energy mean nothing is playing (Sentry SCREENSHARE-NATIVE-F: 100 KB of Opus every 5 s,
//! totalAudioEnergy 0.0 for a whole session).
use std::collections::{HashMap, HashSet};

use serde_json::Value;

/// More than DTX silence (a few bytes a second): about 6 kbps of real Opus over a 5 s stats tick.
const AUDIBLE_BYTES: u64 = 4_000;
/// Stats ticks (5 s each) of silence before acting.
const STRIKES: u32 = 2;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Reopen the output device.
    Restart,
    /// Still silent after the restart: say so once, in the log and in Sentry.
    Report,
}

#[derive(Default)]
pub struct Watchdog {
    last: HashMap<String, (u64, f64)>,
    strikes: u32,
    restarted: bool,
}

/// (track, bytesReceived, totalAudioEnergy) of each remote audio in a lib.rs stats snapshot.
pub fn audio(snapshot: &Value) -> Vec<(String, u64, f64)> {
    snapshot["inbound"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|stat| stat["kind"] == "audio")
        .filter_map(|stat| Some((stat["trackIdentifier"].as_str()?.to_owned(), stat["bytesReceived"].as_u64()?, stat["totalAudioEnergy"].as_f64()?)))
        .collect()
}

impl Watchdog {
    /// One stats tick. `off`: tracks switched off here (their silence is on purpose); `output_on`:
    /// the room sound is on, so the platform device is the one that should be playing.
    pub fn tick(&mut self, audio: &[(String, u64, f64)], off: &HashSet<String>, output_on: bool) -> Action {
        let (mut arriving, mut playing) = (false, false);
        let mut next = HashMap::new();
        for (track, bytes, energy) in audio {
            if let Some((last_bytes, last_energy)) = self.last.get(track).filter(|_| !off.contains(track)) {
                if bytes.saturating_sub(*last_bytes) >= AUDIBLE_BYTES {
                    arriving = true;
                    // One mixer plays every track: any track that gained energy shows the device pulls.
                    playing |= energy > last_energy;
                }
            }
            next.insert(track.clone(), (*bytes, *energy));
        }
        self.last = next;
        if playing {
            self.restarted = false;
        }
        if !(arriving && !playing && output_on) {
            self.strikes = 0;
            return Action::None;
        }
        self.strikes += 1;
        match (self.strikes, self.restarted) {
            (STRIKES, false) => {
                self.restarted = true;
                self.strikes = 0;
                Action::Restart
            }
            (STRIKES, true) => Action::Report,
            _ => Action::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tick(watchdog: &mut Watchdog, bytes: u64, energy: f64) -> Action {
        watchdog.tick(&[("screen".into(), bytes, energy)], &HashSet::new(), true)
    }

    #[test]
    fn reads_remote_audio_from_a_snapshot() {
        let snapshot = json!({"inbound": [
            {"kind": "audio", "trackIdentifier": "a", "bytesReceived": 31405, "totalAudioEnergy": 0.0},
            {"kind": "video", "trackIdentifier": "v", "bytesReceived": 1522119, "totalAudioEnergy": 0.0},
        ]});
        assert_eq!(audio(&snapshot), vec![("a".to_owned(), 31405, 0.0)]);
    }

    /// The bytes of SCREENSHARE-NATIVE-F: audio kept arriving, totalAudioEnergy stayed 0.0.
    #[test]
    fn audio_that_arrives_and_never_plays_restarts_the_output_once_then_reports() {
        let mut watchdog = Watchdog::default();
        assert_eq!(tick(&mut watchdog, 31_405, 0.0), Action::None, "the first tick only sets the baseline");
        assert_eq!(tick(&mut watchdog, 101_064, 0.0), Action::None);
        assert_eq!(tick(&mut watchdog, 194_108, 0.0), Action::Restart);
        // DTX silence from the sharer says nothing either way.
        assert_eq!(tick(&mut watchdog, 194_156, 0.0), Action::None);
        assert_eq!(tick(&mut watchdog, 216_002, 0.0), Action::None);
        assert_eq!(tick(&mut watchdog, 330_410, 0.0), Action::Report);
        assert_eq!(tick(&mut watchdog, 450_000, 0.0), Action::None, "reported once, no loop");
        assert_eq!(tick(&mut watchdog, 570_000, 0.0), Action::None);
    }

    #[test]
    fn playing_audio_never_restarts_and_rearms_after_a_recovery() {
        let mut watchdog = Watchdog::default();
        let mut energy = 0.0;
        for bytes in (1..10).map(|i| i * 100_000) {
            energy += 0.5;
            assert_eq!(tick(&mut watchdog, bytes, energy), Action::None);
        }
        // The device goes away later: one restart, and once it plays again a later loss restarts too.
        assert_eq!(tick(&mut watchdog, 1_100_000, energy), Action::None);
        assert_eq!(tick(&mut watchdog, 1_200_000, energy), Action::Restart);
        assert_eq!(tick(&mut watchdog, 1_300_000, energy + 0.5), Action::None);
        assert_eq!(tick(&mut watchdog, 1_400_000, energy + 0.5), Action::None);
        assert_eq!(tick(&mut watchdog, 1_500_000, energy + 0.5), Action::Restart);
    }

    #[test]
    fn silence_on_purpose_is_left_alone() {
        let off = HashSet::from(["screen".to_owned()]);
        let mut muted = Watchdog::default();
        for bytes in (1..6).map(|i| i * 100_000) {
            assert_eq!(muted.tick(&[("screen".into(), bytes, 0.0)], &off, true), Action::None, "volume 0 or Silenciar");
        }
        let mut sound_off = Watchdog::default();
        for bytes in (1..6).map(|i| i * 100_000) {
            assert_eq!(sound_off.tick(&[("screen".into(), bytes, 0.0)], &HashSet::new(), false), Action::None, "room sound off");
        }
    }
}
