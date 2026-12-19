//! Several screens or windows at once (up to MAX): who they are for the room and which one sends
//! sound. The main share is "screen", the extras take desktop_native::EXTRA_SHARES in order.
use std::collections::HashMap;

use desktop_native::{
    EXTRA_SHARES,
    session::ScreenShareInfo,
    sources::{Source, SourceKind},
};

pub const MAX: usize = 1 + EXTRA_SHARES.len();

/// One share that is on, or starting.
#[derive(Clone, Debug)]
pub struct LiveShare {
    pub id: String,
    pub source: Source,
    /// Its capture has an audio track (the wizard's switch was on), which can be held or sent.
    pub has_audio: bool,
    /// Its 🔊 in the dock menu: the person wants this share's sound.
    pub wants: bool,
    /// What the room sees: "Tela 1" or the app's name, never a window title.
    pub label: String,
    /// When it was asked for, and whether the engine has reported it since (app::sync_shares).
    pub started: std::time::Instant,
    pub seen: bool,
}

/// The id the next extra takes, None at MAX.
pub fn next_id(shares: &[LiveShare]) -> Option<&'static str> {
    EXTRA_SHARES.into_iter().find(|id| !shares.iter().any(|share| share.id == *id))
}

/// The room's name for `source`: a screen keeps its title ("Tela 1"); a window says its app
/// ("Chrome"), with a number when that app is already shared ("Chrome 2").
pub fn label(source: &Source, names: &HashMap<u32, String>, others: &[LiveShare]) -> String {
    let base = if source.kind == SourceKind::Screen {
        source.title.clone()
    } else {
        names.get(&source.pid).map_or_else(|| "Janela".to_owned(), |exe| app_name(exe))
    };
    let taken = |name: &str| others.iter().any(|share| share.label == name);
    let label = (1..=MAX + 1).map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") }).find(|name| !taken(name)).unwrap_or(base);
    // MAX_LABEL in Packet.kt: the server drops a longer list.
    label.chars().take(40).collect()
}

/// "chrome.exe" as "Chrome".
fn app_name(exe: &str) -> String {
    let stem = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    let stem = stem.strip_suffix(".exe").or_else(|| stem.strip_suffix(".EXE")).unwrap_or(stem);
    let mut chars = stem.chars();
    chars.next().map_or_else(|| "Janela".to_owned(), |first| first.to_uppercase().chain(chars).collect())
}

/// Which shares send their sound (plan's rule U): one screen with the computer's sound covers
/// every app, so only the first such screen sends and no window does; with no screen sending,
/// each window sends its app, once per process (two Chrome windows are the same sound).
pub fn effective_audio(shares: &[LiveShare]) -> Vec<bool> {
    let wanted = |share: &LiveShare| share.has_audio && share.wants;
    if let Some(screen) = shares.iter().position(|share| share.source.kind == SourceKind::Screen && wanted(share)) {
        return (0..shares.len()).map(|index| index == screen).collect();
    }
    let mut seen = Vec::new();
    shares
        .iter()
        .map(|share| {
            let send = wanted(share) && !seen.contains(&share.source.pid);
            if send {
                seen.push(share.source.pid);
            }
            send
        })
        .collect()
}

/// `send-screen-shares` for the shares that are on.
pub fn infos(shares: &[LiveShare]) -> Vec<ScreenShareInfo> {
    shares
        .iter()
        .zip(effective_audio(shares))
        .map(|(share, audio)| ScreenShareInfo {
            stream_id: share.id.clone(),
            label: share.label.clone(),
            kind: if share.source.kind == SourceKind::Screen { "screen" } else { "window" }.into(),
            audio,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share(id: &str, kind: SourceKind, pid: u32, wants: bool) -> LiveShare {
        let source = Source { id: id.into(), title: id.into(), hwnd: 1, pid, rect: (0, 0, 10, 10), kind };
        LiveShare { id: id.into(), source, has_audio: true, wants, label: id.into(), started: std::time::Instant::now(), seen: false }
    }

    #[test]
    fn one_screen_with_sound_covers_the_windows() {
        let (screen, window) = (SourceKind::Screen, SourceKind::Window);
        // Screen + window A: only the screen; the window's app is in it already.
        assert_eq!(effective_audio(&[share("screen", window, 1, true), share("screen-2", screen, 0, true)]), [false, true]);
        // Two screens: the first one with sound, never both (the same mix twice).
        assert_eq!(effective_audio(&[share("screen", screen, 0, true), share("screen-2", screen, 0, true)]), [true, false]);
        // The screen muted in the menu: the windows get their own sound back.
        assert_eq!(effective_audio(&[share("screen", screen, 0, false), share("screen-2", window, 1, true), share("screen-3", window, 2, true)]), [false, true, true]);
        // Two windows of one app: once.
        assert_eq!(effective_audio(&[share("screen", window, 7, true), share("screen-2", window, 7, true)]), [true, false]);
        let mut silent = share("screen", window, 1, true);
        silent.has_audio = false;
        assert_eq!(effective_audio(&[silent, share("screen-2", window, 1, true)]), [false, true]);
    }

    #[test]
    fn windows_go_by_their_app_and_ids_by_order() {
        let window = |pid| Source { id: "w".into(), title: "Secret tab title".into(), hwnd: 1, pid, rect: (0, 0, 1, 1), kind: SourceKind::Window };
        let names = HashMap::from([(1, "chrome.exe".to_owned()), (2, "C:\\Games\\cs2.EXE".to_owned())]);
        assert_eq!(label(&window(1), &names, &[]), "Chrome");
        assert_eq!(label(&window(2), &names, &[]), "Cs2");
        assert_eq!(label(&window(9), &names, &[]), "Janela");
        let mut chrome = share("screen", SourceKind::Window, 1, true);
        chrome.label = "Chrome".into();
        assert_eq!(label(&window(1), &names, &[chrome.clone()]), "Chrome 2");
        let screen = Source { kind: SourceKind::Screen, title: "Tela 2".into(), ..window(0) };
        assert_eq!(label(&screen, &names, &[chrome.clone()]), "Tela 2");
        assert_eq!(next_id(&[chrome.clone()]), Some("screen-2"));
        let second = share("screen-2", SourceKind::Window, 1, true);
        assert_eq!(next_id(&[chrome.clone(), second.clone()]), Some("screen-3"));
        assert_eq!(next_id(&[chrome, second, share("screen-3", SourceKind::Window, 1, true)]), None);
        let infos = infos(&[share("screen", SourceKind::Screen, 0, true)]);
        assert_eq!((infos[0].kind.as_str(), infos[0].audio), ("screen", true));
    }
}
