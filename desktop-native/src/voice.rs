//! Remote voices for the speaking ring and "Silenciar áudio para você". A voice is a remote audio
//! track whose stream has no video, as in the web's onTrack (handleRemoteAudio); a shared screen's
//! audio travels with its video and is left alone.
use std::collections::{HashMap, HashSet};

use libwebrtc::{audio_track::RtcAudioTrack, stats::RtcStats};

/// The local microphone track id (`create_device_audio_track("microphone")`).
pub const MICROPHONE: &str = "microphone";

#[derive(Default)]
pub struct Voices {
    tracks: HashMap<String, Vec<RtcAudioTrack>>,
    muted: HashSet<String>,
    /// "Volume para você", 0..1, per peer: the voice, and the audio that travels with a shared screen.
    volumes: HashMap<String, f64>,
    screens: HashMap<String, Vec<RtcAudioTrack>>,
    screen_volumes: HashMap<String, f64>,
}

/// 0 disables the track (libwebrtc then plays silence); above, the remote source's playout gain.
fn apply(track: &RtcAudioTrack, volume: f64) {
    track.set_enabled(volume > 0.0);
    if volume > 0.0 {
        track.set_volume(volume);
    }
}

fn keep(tracks: &mut Vec<RtcAudioTrack>, track: RtcAudioTrack) {
    if !tracks.iter().any(|known| known.id() == track.id()) {
        tracks.push(track);
    }
}

impl Voices {
    pub fn add(&mut self, peer: &str, track: RtcAudioTrack) {
        // A voice arriving after "Silenciar" or a volume change (renegotiation, mic turned on later) starts like the others.
        if self.muted.contains(peer) {
            track.set_enabled(false);
        } else if let Some(volume) = self.volumes.get(peer) {
            apply(&track, *volume);
        }
        keep(self.tracks.entry(peer.to_owned()).or_default(), track);
    }

    /// The audio of a shared screen: not a voice, but it has its own volume on the screen tile.
    pub fn add_screen(&mut self, peer: &str, track: RtcAudioTrack) {
        if let Some(volume) = self.screen_volumes.get(peer) {
            apply(&track, *volume);
        }
        keep(self.screens.entry(peer.to_owned()).or_default(), track);
    }

    pub fn remove(&mut self, peer: &str) {
        self.tracks.remove(peer);
        self.muted.remove(peer);
        self.volumes.remove(peer);
        self.screens.remove(peer);
        self.screen_volumes.remove(peer);
    }

    /// How many tracks took it: 0 is a volume kept for tracks still to come.
    pub fn set_volume(&mut self, peer: &str, volume: f64, screen: bool) -> usize {
        let (tracks, volumes) = if screen { (&self.screens, &mut self.screen_volumes) } else { (&self.tracks, &mut self.volumes) };
        volumes.insert(peer.to_owned(), volume);
        if !screen {
            self.muted.remove(peer);
        }
        let tracks = tracks.get(peer).map_or(&[][..], Vec::as_slice);
        for track in tracks {
            apply(track, volume);
        }
        tracks.len()
    }

    /// A disabled remote audio track plays silence: libwebrtc sets its output volume to 0.
    pub fn set_muted(&mut self, peer: &str, muted: bool) {
        if muted {
            self.muted.insert(peer.to_owned());
        } else {
            self.muted.remove(peer);
        }
        for track in self.tracks.get(peer).into_iter().flatten() {
            track.set_enabled(!muted);
        }
    }

    /// Remote audio switched off here ("Silenciar", volume 0): it plays silence on purpose.
    pub fn disabled(&self) -> HashSet<String> {
        self.tracks.values().chain(self.screens.values()).flatten().filter(|track| !track.enabled()).map(RtcAudioTrack::id).collect()
    }

    /// Every remote audio track with the gain it plays at: 0 when switched off here.
    pub fn gains(&self) -> Vec<(RtcAudioTrack, f64)> {
        let gains = |tracks: &HashMap<String, Vec<RtcAudioTrack>>, volumes: &HashMap<String, f64>| {
            tracks
                .iter()
                .flat_map(|(peer, tracks)| tracks.iter().map(move |track| (peer, track)))
                .map(|(peer, track)| (track.clone(), if track.enabled() { volumes.get(peer).copied().unwrap_or(1.0) } else { 0.0 }))
                .collect::<Vec<_>>()
        };
        let mut all = gains(&self.tracks, &self.volumes);
        all.extend(gains(&self.screens, &self.screen_volumes));
        all
    }

    pub fn ids(&self, peer: &str) -> HashSet<String> {
        self.tracks.get(peer).into_iter().flatten().map(RtcAudioTrack::id).collect()
    }
}

/// (loudest voice of the peer, local microphone), 0..1 as the WebRTC `audioLevel`.
pub fn levels(stats: &[RtcStats], voices: &HashSet<String>) -> (f64, f64) {
    stats.iter().fold((0.0, 0.0), |(remote, local), stat| match stat {
        RtcStats::InboundRtp(value) if value.stream.kind == "audio" && voices.contains(&value.inbound.track_identifier) => {
            (remote.max(value.inbound.audio_level), local)
        }
        RtcStats::MediaSource(value) if value.source.kind == "audio" && value.source.track_identifier == MICROPHONE => {
            (remote, local.max(value.audio.audio_level))
        }
        _ => (remote, local),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use libwebrtc::stats::{InboundRtpStats, MediaSourceStats};

    fn inbound(track: &str, kind: &str, level: f64) -> RtcStats {
        let mut stat = InboundRtpStats::default();
        stat.stream.kind = kind.into();
        stat.inbound.track_identifier = track.into();
        stat.inbound.audio_level = level;
        RtcStats::InboundRtp(stat)
    }

    fn source(track: &str, level: f64) -> RtcStats {
        let mut stat = MediaSourceStats::default();
        stat.source.kind = "audio".into();
        stat.source.track_identifier = track.into();
        stat.audio.audio_level = level;
        RtcStats::MediaSource(stat)
    }

    #[test]
    fn only_voices_and_the_microphone_count() {
        let voices = HashSet::from(["voice".to_owned()]);
        let stats = [
            inbound("voice", "audio", 0.2),
            inbound("screen-audio", "audio", 0.9),
            inbound("voice", "video", 0.8),
            source(MICROPHONE, 0.3),
            source("screen-audio", 0.7),
        ];
        assert_eq!(levels(&stats, &voices), (0.2, 0.3), "screen audio and video never count as speaking");
        assert_eq!(levels(&[], &voices), (0.0, 0.0));
    }

    /// A shared screen's audio, sent as attach_real_screen does (video, then audio, stream "screen"):
    /// on_track must file it as the screen's audio, and its volume must change what plays.
    #[test]
    #[ignore = "two peer connections over loopback, ~10 s"]
    fn a_screen_volume_changes_what_plays() {
        use std::time::{Duration, Instant};

        use libwebrtc::{
            audio_frame::AudioFrame,
            audio_source::{AudioSourceOptions, native::NativeAudioSource},
            ice_candidate::IceCandidate,
            media_stream_track::MediaStreamTrack,
            peer_connection::OfferOptions,
            peer_connection_factory::{PeerConnectionFactory, RtcConfiguration, native::PeerConnectionFactoryExt},
            rtp_transceiver::{RtpTransceiverDirection, RtpTransceiverInit},
            video_source::{VideoResolution, native::NativeVideoSource},
        };

        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let sender = PeerConnectionFactory::default();
            let viewer = PeerConnectionFactory::default();
            viewer.set_adm_playout_enabled(false);
            let alice = sender.create_peer_connection(RtcConfiguration::default()).unwrap();
            let bob = viewer.create_peer_connection(RtcConfiguration::default()).unwrap();
            let video = NativeVideoSource::new(VideoResolution { width: 64, height: 64 }, true);
            let audio = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 0);
            let init = || RtpTransceiverInit { direction: RtpTransceiverDirection::SendRecv, stream_ids: vec!["screen".into()], send_encodings: Vec::new() };
            alice.add_transceiver(sender.create_video_track("screen", video).into(), init()).unwrap();
            alice.add_transceiver(sender.create_audio_track("screen-audio", audio.clone()).into(), init()).unwrap();
            let voices = std::sync::Arc::new(std::sync::Mutex::new(Voices::default()));
            let track_voices = voices.clone();
            bob.on_track(Some(Box::new(move |event| {
                if let MediaStreamTrack::Audio(track) = event.track {
                    // As lib.rs's on_track.
                    if event.streams.first().is_none_or(|stream| stream.video_tracks().is_empty()) {
                        track_voices.lock().unwrap().add("alice", track);
                    } else {
                        track_voices.lock().unwrap().add_screen("alice", track);
                    }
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

            let mut phase = 0f64;
            let mut energy_over = async |seconds: u64| {
                let energy = async || {
                    bob.get_stats().await.unwrap().into_iter().find_map(|stat| match stat {
                        RtcStats::InboundRtp(value) if value.stream.kind == "audio" => Some(value.inbound.total_audio_energy),
                        _ => None,
                    }).unwrap_or(0.0)
                };
                let start_energy = energy().await;
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(seconds) {
                    while let Ok((mid, index, candidate)) = from_alice.try_recv() {
                        let _ = bob.add_ice_candidate(IceCandidate::parse(&mid, index, &candidate).unwrap()).await;
                    }
                    while let Ok((mid, index, candidate)) = from_bob.try_recv() {
                        let _ = alice.add_ice_candidate(IceCandidate::parse(&mid, index, &candidate).unwrap()).await;
                    }
                    let data: Vec<i16> = (0..480).map(|_| { phase += std::f64::consts::TAU * 440.0 / 48_000.0; (phase.sin() * 8_000.0) as i16 }).collect();
                    let _ = audio.capture_frame(&AudioFrame { data: data.as_slice().into(), sample_rate: 48_000, num_channels: 1, samples_per_channel: 480 }).await;
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                energy().await - start_energy
            };
            energy_over(2).await;
            let full = energy_over(3).await;
            {
                let voices = voices.lock().unwrap();
                assert_eq!((voices.tracks.len(), voices.screens.len()), (0, 1), "filed as the screen's audio, not a voice");
            }
            voices.lock().unwrap().set_volume("alice", 0.2, true);
            energy_over(1).await;
            let quiet = energy_over(3).await;
            eprintln!("screen audio energy over 3 s: {full:.4} at 100%, {quiet:.4} at 20%");
            assert!(full > 0.0);
            // Energy is power: 20% volume is 4% of it.
            assert!(quiet < full * 0.1, "the volume did not change what plays: {full:.4} -> {quiet:.4}");
            alice.close();
            bob.close();
        });
    }
}
