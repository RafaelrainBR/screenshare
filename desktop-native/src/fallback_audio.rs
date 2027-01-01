//! A second way to the speakers when the platform ADM cannot open them (SCREENSHARE-NATIVE-G:
//! playoutInitialized false from the first second, and again after a restart). libwebrtc's Windows
//! ADM only offers the device 16-bit PCM at a few rates, mono or stereo, without conversion, so a
//! device set to another format refuses it and the room stays silent. Here the voice engine plays
//! on the fork's synthetic ADM (which still pulls and decodes every track), each remote track feeds
//! a NativeAudioStream, and the mix goes to WASAPI with AUTOCONVERTPCM, which Windows converts to
//! whatever the device uses (as sounds.rs does for the room tones).
use std::collections::{HashMap, VecDeque};

pub const RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;
/// 200 ms of interleaved stereo per track: a late writer drops the oldest audio, not the newest.
const MAX_QUEUED: usize = RATE as usize / 5 * CHANNELS;

/// Per track: its gain ("Volume para você", 0 when silenced) and the samples not yet played.
pub type Queues = HashMap<String, (f64, VecDeque<i16>)>;

pub fn push(queue: &mut VecDeque<i16>, samples: &[i16]) {
    queue.extend(samples);
    let excess = queue.len().saturating_sub(MAX_QUEUED);
    queue.drain(..excess);
}

/// `samples` interleaved samples of every track, summed with their gains; silence where a track has none.
pub fn mix(queues: &mut Queues, samples: usize) -> Vec<i16> {
    let mut sum = vec![0f64; samples];
    for (gain, queue) in queues.values_mut() {
        let take = samples.min(queue.len());
        for (slot, sample) in sum.iter_mut().zip(queue.drain(..take)) {
            *slot += f64::from(sample) * *gain;
        }
    }
    sum.into_iter().map(|value| value.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16).collect()
}

#[cfg(windows)]
pub use output::Output;

#[cfg(windows)]
mod output {
    use std::{
        collections::HashMap,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };

    use libwebrtc::{
        audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions},
        audio_track::RtcAudioTrack,
    };
    use tokio::{runtime::Handle, task::JoinHandle};
    use tokio_stream::StreamExt;

    use super::{CHANNELS, Queues, RATE, mix, push};

    pub struct Output {
        queues: Arc<Mutex<Queues>>,
        feeds: HashMap<String, JoinHandle<()>>,
        stop: Arc<AtomicBool>,
        runtime: Handle,
    }

    impl Output {
        /// Plays on `device` (an id from audioDevices), or on the system default.
        pub fn start(device: Option<String>, runtime: Handle) -> Result<Self, String> {
            let queues = Arc::new(Mutex::new(Queues::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let (ready_tx, ready) = std::sync::mpsc::channel();
            let (render_queues, render_stop) = (queues.clone(), stop.clone());
            std::thread::Builder::new()
                .name("fallback-audio".into())
                .spawn(move || {
                    // SAFETY: COM and WASAPI calls on this thread only; buffers come from the render client.
                    let result = unsafe { render(device.as_deref(), &render_queues, &render_stop, &ready_tx) };
                    if let Err(error) = result {
                        // Also after a start: a device that goes away ends the output here, silently but for this line.
                        eprintln!("fallback audio: stopped: {error}");
                        let _ = ready_tx.send(Err(error.to_string()));
                    }
                })
                .map_err(|error| error.to_string())?;
            ready.recv_timeout(Duration::from_secs(5)).map_err(|_| "fallback output did not start".to_owned())??;
            Ok(Self { queues, feeds: HashMap::new(), stop, runtime })
        }

        /// The remote tracks to play and their gains: new ones start feeding, gone ones stop.
        pub fn sync(&mut self, tracks: Vec<(RtcAudioTrack, f64)>) {
            let mut queues = self.queues.lock().unwrap();
            let ids: Vec<String> = tracks.iter().map(|(track, _)| track.id()).collect();
            self.feeds.retain(|id, feed| {
                let keep = ids.contains(id);
                if !keep {
                    feed.abort();
                    queues.remove(id);
                }
                keep
            });
            for (track, gain) in tracks {
                let id = track.id();
                queues.entry(id.clone()).or_default().0 = gain;
                if self.feeds.contains_key(&id) {
                    continue;
                }
                let feed_queues = self.queues.clone();
                let feed_id = id.clone();
                self.feeds.insert(
                    id,
                    self.runtime.spawn(async move {
                        let options = NativeAudioStreamOptions { queue_size_frames: Some(10) };
                        let mut stream = NativeAudioStream::with_options(track, RATE as i32, CHANNELS as i32, options);
                        while let Some(frame) = stream.next().await {
                            if let Some((_, queue)) = feed_queues.lock().unwrap().get_mut(&feed_id) {
                                push(queue, &frame.data);
                            }
                        }
                    }),
                );
            }
        }
    }

    impl Drop for Output {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            for feed in self.feeds.values() {
                feed.abort();
            }
        }
    }

    unsafe fn render(
        device: Option<&str>,
        queues: &Mutex<Queues>,
        stop: &AtomicBool,
        ready: &std::sync::mpsc::Sender<Result<(), String>>,
    ) -> windows::core::Result<()> {
        use windows::Win32::{
            Media::Audio::{
                AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient,
                IAudioRenderClient, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eConsole, eRender,
                Endpoints::IAudioEndpointVolume,
            },
            System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree},
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let endpoint = match device {
                Some(id) => devices.GetDevice(&windows::core::HSTRING::from(id))?,
                None => devices.GetDefaultAudioEndpoint(eRender, eConsole)?,
            };
            let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
            // SCREENSHARE-NATIVE-G still heard nothing through this output: the log says why next time.
            let mix_format = client.GetMixFormat()?;
            let (channels, rate, bits, tag) = { let f = *mix_format; (f.nChannels, f.nSamplesPerSec, f.wBitsPerSample, f.wFormatTag) };
            CoTaskMemFree(Some(mix_format.cast_const().cast()));
            // What libwebrtc's ADM asks for first (16-bit 48 kHz stereo, no conversion): S_FALSE or an error means it refuses.
            let plain = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 192_000, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            let mut closest: *mut WAVEFORMATEX = std::ptr::null_mut();
            let plain_verdict = client.IsFormatSupported(AUDCLNT_SHAREMODE_SHARED, &plain, Some(&mut closest));
            if !closest.is_null() {
                CoTaskMemFree(Some(closest.cast_const().cast()));
            }
            let endpoint_volume = endpoint.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok();
            let endpoint_muted = endpoint_volume.as_ref().and_then(|volume| volume.GetMute().ok()).map(|muted| muted.as_bool());
            let endpoint_level = endpoint_volume.as_ref().and_then(|volume| volume.GetMasterVolumeLevelScalar().ok());
            eprintln!(
                "fallback audio: {} device, mix {channels} ch {rate} Hz {bits}-bit tag {tag:#x}; 16-bit 48 kHz stereo: {plain_verdict:?}; device muted {endpoint_muted:?} volume {endpoint_level:?}",
                if device.is_some() { "chosen" } else { "default" }
            );
            let block = (CHANNELS * 2) as u16;
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: CHANNELS as u16,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * u32::from(block),
                nBlockAlign: block,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            // 100 ms of buffer, topped up every 10 ms.
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 1_000_000, 0, &format, None)?;
            let renderer: IAudioRenderClient = client.GetService()?;
            let size = client.GetBufferSize()?;
            client.Start()?;
            // This app's own line in the Windows volume mixer.
            let session = client.GetService::<ISimpleAudioVolume>().ok();
            eprintln!(
                "fallback audio: playing; app muted {:?} volume {:?}",
                session.as_ref().and_then(|s| s.GetMute().ok()).map(|muted| muted.as_bool()),
                session.as_ref().and_then(|s| s.GetMasterVolume().ok())
            );
            let _ = ready.send(Ok(()));
            // Every 5 s: what reached the device, so silence in the room tells "nothing to play" from "played, not heard".
            let (mut written, mut peak, mut since) = (0u64, 0u16, std::time::Instant::now());
            while !stop.load(Ordering::Acquire) {
                let frames = size.saturating_sub(client.GetCurrentPadding()?);
                if frames > 0 {
                    let mixed = mix(&mut queues.lock().unwrap(), frames as usize * CHANNELS);
                    written += u64::from(frames);
                    peak = mixed.iter().map(|sample| sample.unsigned_abs()).fold(peak, u16::max);
                    let buffer = renderer.GetBuffer(frames)?;
                    std::ptr::copy_nonoverlapping(mixed.as_ptr(), buffer.cast::<i16>(), mixed.len());
                    renderer.ReleaseBuffer(frames, 0)?;
                }
                if since.elapsed() >= Duration::from_secs(5) {
                    let tracks = queues.lock().unwrap().iter().map(|(_, (gain, _))| format!("{:.0}%", gain * 100.0)).collect::<Vec<_>>().join(" ");
                    eprintln!("fallback audio: {written} frames in 5 s, peak {peak}, tracks [{tracks}]");
                    (written, peak, since) = (0, 0, std::time::Instant::now());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            client.Stop()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_tracks_with_their_gains_and_pads_with_silence() {
        let mut queues = Queues::new();
        queues.insert("voice".into(), (1.0, VecDeque::from(vec![1_000, 1_000, 1_000, 1_000])));
        queues.insert("screen".into(), (0.5, VecDeque::from(vec![2_000, 2_000])));
        queues.insert("muted".into(), (0.0, VecDeque::from(vec![9_000; 4])));
        assert_eq!(mix(&mut queues, 6), vec![2_000, 2_000, 1_000, 1_000, 0, 0]);
        assert!(queues.values().all(|(_, queue)| queue.is_empty()), "what played is gone, muted audio too");
    }

    #[test]
    fn loud_sums_clip_instead_of_wrapping() {
        let mut queues = Queues::new();
        queues.insert("a".into(), (1.0, VecDeque::from(vec![30_000, -30_000])));
        queues.insert("b".into(), (1.0, VecDeque::from(vec![30_000, -30_000])));
        assert_eq!(mix(&mut queues, 2), vec![i16::MAX, i16::MIN]);
    }

    #[test]
    fn a_backlog_keeps_only_the_newest_200_ms() {
        let mut queue = VecDeque::new();
        push(&mut queue, &vec![1; MAX_QUEUED]);
        push(&mut queue, &[2, 3]);
        assert_eq!(queue.len(), MAX_QUEUED);
        assert_eq!(queue.iter().rev().take(2).copied().collect::<Vec<_>>(), vec![3, 2]);
    }

    /// The whole way out, as on the PC of SCREENSHARE-NATIVE-G: a peer's 1873 Hz tone arrives, the
    /// platform output stays off (synthetic ADM), and the fallback output must put it on the speakers,
    /// measured on the default device's loopback.
    #[cfg(windows)]
    #[test]
    #[ignore = "plays a quiet tone on the speakers"]
    fn a_remote_tone_reaches_the_speakers_through_the_fallback() {
        use std::time::{Duration, Instant};

        use libwebrtc::{
            audio_frame::AudioFrame,
            audio_source::{AudioSourceOptions, native::NativeAudioSource},
            ice_candidate::IceCandidate,
            media_stream_track::MediaStreamTrack,
            peer_connection::OfferOptions,
            peer_connection_factory::{PeerConnectionFactory, RtcConfiguration, native::PeerConnectionFactoryExt},
        };
        use windows::Win32::{
            Media::Audio::{AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender},
            System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
        };

        // The speakers' mix, reduced to the tone's amplitude (Goertzel) per 0.25 s block.
        let level = std::sync::Arc::new(std::sync::Mutex::new(Vec::<f32>::new()));
        let capturing = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let capture = {
            let (level, capturing) = (level.clone(), capturing.clone());
            // SAFETY: plain COM calls on this thread; the mix format is 32-bit float, as asserted.
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
                let client: IAudioClient = devices.GetDefaultAudioEndpoint(eRender, eConsole).unwrap().Activate(CLSCTX_ALL, None).unwrap();
                let format = client.GetMixFormat().unwrap();
                let (channels, rate) = (usize::from((*format).nChannels), f64::from((*format).nSamplesPerSec));
                let bits = (*format).wBitsPerSample;
                assert_eq!(bits, 32, "a float mix format");
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, format, None).unwrap();
                let reader: IAudioCaptureClient = client.GetService().unwrap();
                client.Start().unwrap();
                let block = (rate / 4.0) as usize;
                let mut samples: Vec<f32> = Vec::with_capacity(block);
                while capturing.load(std::sync::atomic::Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(10));
                    while reader.GetNextPacketSize().unwrap_or(0) > 0 {
                        let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                        if reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                            break;
                        }
                        // A silent packet's buffer is undefined: count it as zeros.
                        if flags & 2 != 0 {
                            samples.extend(std::iter::repeat_n(0.0, frames as usize));
                        } else {
                            let mix = std::slice::from_raw_parts(data.cast::<f32>(), frames as usize * channels);
                            samples.extend(mix.iter().step_by(channels));
                        }
                        let _ = reader.ReleaseBuffer(frames);
                        while samples.len() >= block {
                            let coefficient = 2.0 * (std::f64::consts::TAU * 1_873.0 / rate).cos();
                            let (mut s1, mut s2) = (0f64, 0f64);
                            for sample in samples.drain(..block) {
                                let s0 = f64::from(sample) + coefficient * s1 - s2;
                                s2 = s1;
                                s1 = s0;
                            }
                            level.lock().unwrap().push(((s1 * s1 + s2 * s2 - coefficient * s1 * s2).max(0.0).sqrt() * 2.0 / block as f64) as f32);
                        }
                    }
                }
                let _ = client.Stop();
            })
        };
        let median = || {
            let mut blocks = std::mem::take(&mut *level.lock().unwrap());
            blocks.sort_by(f32::total_cmp);
            blocks.get(blocks.len() / 2).copied().unwrap_or(0.0)
        };

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (before, during) = runtime.block_on(async {
            let sender = PeerConnectionFactory::default();
            let viewer = PeerConnectionFactory::default();
            // The platform output off, as after the failed InitPlayout: the synthetic ADM pulls the audio.
            viewer.set_adm_playout_enabled(false);
            let alice = sender.create_peer_connection(RtcConfiguration::default()).unwrap();
            let bob = viewer.create_peer_connection(RtcConfiguration::default()).unwrap();
            let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 0);
            alice.add_track(sender.create_audio_track("voice", source.clone()).into(), &["voice"]).unwrap();
            let (track_tx, track_rx) = std::sync::mpsc::channel();
            bob.on_track(Some(Box::new(move |event| {
                if let MediaStreamTrack::Audio(track) = event.track {
                    let _ = track_tx.send(track);
                }
            })));
            let (to_bob, from_alice) = std::sync::mpsc::channel();
            let (to_alice, from_bob) = std::sync::mpsc::channel();
            alice.on_ice_candidate(Some(Box::new(move |c| drop(to_bob.send((c.sdp_mid(), c.sdp_mline_index(), c.candidate()))))));
            bob.on_ice_candidate(Some(Box::new(move |c| drop(to_alice.send((c.sdp_mid(), c.sdp_mline_index(), c.candidate()))))));
            let offer = alice.create_offer(OfferOptions::default()).await.unwrap();
            alice.set_local_description(offer.clone()).await.unwrap();
            bob.set_remote_description(offer).await.unwrap();
            let answer = bob.create_answer(Default::default()).await.unwrap();
            bob.set_local_description(answer.clone()).await.unwrap();
            alice.set_remote_description(answer).await.unwrap();
            let track = track_rx.recv_timeout(Duration::from_secs(5)).expect("the remote audio track");

            let mut phase = 0f64;
            let mut output = None;
            let mut before = 0.0;
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(8) {
                while let Ok((mid, index, candidate)) = from_alice.try_recv() {
                    let _ = bob.add_ice_candidate(IceCandidate::parse(&mid, index, &candidate).unwrap()).await;
                }
                while let Ok((mid, index, candidate)) = from_bob.try_recv() {
                    let _ = alice.add_ice_candidate(IceCandidate::parse(&mid, index, &candidate).unwrap()).await;
                }
                // 5% amplitude: quiet, and far above the room's own 1873 Hz.
                let data: Vec<i16> = (0..480)
                    .map(|_| {
                        phase += std::f64::consts::TAU * 1_873.0 / 48_000.0;
                        (phase.sin() * 0.05 * 32_767.0) as i16
                    })
                    .collect();
                let _ = source.capture_frame(&AudioFrame { data: data.as_slice().into(), sample_rate: 48_000, num_channels: 1, samples_per_channel: 480 }).await;
                // 3 s with the tone arriving and nothing playing it, then the fallback output on.
                if output.is_none() && start.elapsed() > Duration::from_secs(3) {
                    before = median();
                    let mut started = Output::start(None, tokio::runtime::Handle::current()).unwrap();
                    started.sync(vec![(track.clone(), 1.0)]);
                    output = Some(started);
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    median();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            let during = median();
            drop(output);
            alice.close();
            bob.close();
            (before, during)
        });
        capturing.store(false, std::sync::atomic::Ordering::Release);
        let _ = capture.join();
        eprintln!("the remote tone on the speakers: {before:.4} before the fallback, {during:.4} with it");
        assert!(before < 0.005, "the tone played before the fallback: {before:.4}");
        assert!(during > 0.02, "the fallback did not reach the speakers: {during:.4}");
    }
}
