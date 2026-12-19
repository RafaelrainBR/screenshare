//! The share profile; desktop-native/src/ui/profile.rs in Rune.
use std::path::PathBuf;

use desktop_native::share::{SharePreset, SharePriority, ShareProfile};
use rune::{El, col, el, row};

use super::icons;
use super::theme::{self, label, strong};
use crate::app::Message;
use crate::shares::{self, LiveShare};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Fps,
    Priority,
    Bitrate,
}

/// One entry of a field's list, as the web <select> options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: &'static str,
    pub value: u64,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

const fn c(label: &'static str, value: u64) -> Choice {
    Choice { label, value }
}

impl Field {
    pub const ALL: [Self; 3] = [Self::Fps, Self::Priority, Self::Bitrate];

    /// The wizard label; the menu row uses the short one.
    pub fn title(self) -> &'static str {
        match self {
            Self::Fps => "Quadros por segundo",
            Self::Priority => "Se a conexão piorar",
            Self::Bitrate => "Bitrate máximo",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Fps => "Quadros/s",
            Self::Priority => "Se piorar",
            Self::Bitrate => "Bitrate",
        }
    }

    pub fn choices(self) -> &'static [Choice] {
        const FPS: [Choice; 5] = [c("5 fps", 5), c("10 fps", 10), c("15 fps", 15), c("30 fps", 30), c("60 fps", 60)];
        const PRIORITY: [Choice; 3] = [c("Manter nitidez", 0), c("Equilibrar", 1), c("Manter fluidez", 2)];
        const BITRATE: [Choice; 5] = [c("Automático", 0), c("4 Mbps", 4_000_000), c("8 Mbps", 8_000_000), c("15 Mbps", 15_000_000), c("25 Mbps", 25_000_000)];
        match self {
            Self::Fps => &FPS,
            Self::Priority => &PRIORITY,
            Self::Bitrate => &BITRATE,
        }
    }

    fn value(self, profile: ShareProfile) -> u64 {
        match self {
            Self::Fps => profile.fps.into(),
            Self::Priority => priority_index(profile.priority),
            Self::Bitrate => profile.max_bitrate.unwrap_or(0),
        }
    }

    /// The chosen entry; a value outside the list (none today) shows no selection.
    pub fn current(self, profile: ShareProfile) -> Option<Choice> {
        self.choices().iter().copied().find(|choice| choice.value == self.value(profile))
    }

    pub fn set(self, profile: ShareProfile, value: u64) -> ShareProfile {
        match self {
            Self::Fps => ShareProfile { fps: value as u32, ..profile },
            Self::Priority => ShareProfile { priority: PRIORITIES[value as usize % 3], ..profile },
            Self::Bitrate => ShareProfile { max_bitrate: (value > 0).then_some(value), ..profile },
        }
    }
}

const PRIORITIES: [SharePriority; 3] = [SharePriority::Sharpness, SharePriority::Balanced, SharePriority::Smoothness];

fn priority_index(priority: SharePriority) -> u64 {
    PRIORITIES.iter().position(|p| *p == priority).unwrap_or(1) as u64
}

pub fn preset_name(preset: SharePreset) -> &'static str {
    match preset {
        SharePreset::Game => "Jogo",
        SharePreset::Video => "Vídeo",
        SharePreset::Text => "Código e texto",
    }
}

/// SharePreset.matching: None once the profile was customized away from every preset.
pub fn matching(profile: ShareProfile) -> Option<SharePreset> {
    SharePreset::ALL.into_iter().find(|preset| preset.profile() == profile)
}

/// The #share-quality-summary line, without the resolution the native capture does not choose.
pub fn summary(profile: ShareProfile) -> String {
    let priority = ["Nitidez", "Equilíbrio", "Fluidez"][priority_index(profile.priority) as usize];
    let bitrate = profile.max_bitrate.map_or("Bitrate auto".into(), |b| format!("{} Mbps", b / 1_000_000));
    let custom = matching(profile).is_none().then_some("Personalizado".to_owned());
    custom.into_iter().chain([format!("{} fps", profile.fps), priority.into(), bitrate]).collect::<Vec<_>>().join(" · ")
}

/// The web keeps the profile in localStorage; here it is one small JSON file per user.
fn path() -> Option<PathBuf> {
    Some(crate::startup::data_dir()?.join("share-profile.json"))
}

pub fn load() -> ShareProfile {
    path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str::<ShareProfile>(&json).ok())
        .filter(|profile| (1..=60).contains(&profile.fps))
        .unwrap_or_else(|| SharePreset::Video.profile())
}

pub fn save(profile: ShareProfile) {
    if let (Some(path), Ok(json)) = (path(), serde_json::to_string(&profile)) {
        let _ = path.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(path, json);
    }
}

/// Which page of the dock menu is open: the main list, or one field's options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Main,
    Field(Field),
}

/// The web note on what changes live (index.html .share-menu-note and the wizard hint).
pub const LIVE_NOTE: &str = "FPS, prioridade e bitrate mudam durante a transmissão, sem reiniciar. Sem transmissão ativa, ficam salvos para a próxima.";

/// Under every page: a change applies at once while live, or waits for the next share.
fn note(live: bool) -> &'static str {
    if live { "Muda na hora, sem reiniciar a transmissão." } else { "Fica salvo para a próxima tela." }
}

/// What is shared, each with its sound and a stop (the main one stops with "Parar tudo"), and
/// "Adicionar tela ou janela", or why it cannot (`add`: Err with the reason).
fn shares_list(shares: &[LiveShare], add: Result<(), &'static str>) -> El {
    let sending = shares::effective_audio(shares);
    let mut list = col().w_full().gap(2.0).child(el().px(8.0).pt(4.0).child(label("Compartilhando", 11.0, theme::DIM())));
    for (share, send) in shares.iter().zip(sending) {
        let mut line = row().w_full().px(8.0).py(4.0).gap(6.0).center_y().child(label(share.label.as_str(), 14.0, theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0));
        if share.has_audio {
            let (glyph, hint) = match (share.wants, send) {
                (true, true) => (icons::OUTPUT, "Enviando o som · clique para silenciar"),
                (true, false) => (icons::OUTPUT, "O som já vai por outro compartilhamento"),
                (false, _) => (icons::OUTPUT_OFF, "Som silenciado · clique para enviar"),
            };
            let color = if send { theme::TEXT() } else { theme::DIM() };
            let sound = el().size(28.0, 28.0).center().radius(6.0).hover_fill(theme::HOVER()).child(theme::icon(glyph, 16.0, color));
            line = line.child(theme::button(sound, Some(Message::ToggleShareSound(share.id.clone()))).help(hint).help_above());
        }
        if share.id != "screen" {
            let stop = el().size(28.0, 28.0).center().radius(6.0).hover_fill(theme::HOVER()).child(theme::icon(&["M6 6l12 12M18 6 6 18"], 15.0, theme::DIM()));
            line = line.child(theme::button(stop, Some(Message::StopExtra(share.id.clone()))).help("Parar este").help_above());
        }
        list = list.child(line);
    }
    list = list.child(match add {
        Ok(()) => theme::menu_row(label("＋ Adicionar tela ou janela", 14.0, theme::ACCENT()), Message::AddShare),
        Err(reason) => el().w_full().px(8.0).py(6.0).child(label(reason, 12.0, theme::FAINT()).wrap().shrink()),
    });
    if shares.len() > 1 {
        list = list.child(theme::menu_row(label("Parar tudo", 14.0, theme::RED()), Message::StopShare));
    }
    list
}

/// #share-picker: presets, the three fields, and the source; "Ao vivo" while sharing.
/// While live it starts with what is shared (shares_list).
pub fn menu(page: Menu, profile: ShareProfile, live: bool, shares: &[LiveShare], add: Result<(), &'static str>) -> El {
    let mut body = col().w_full().gap(2.0);
    match page {
        Menu::Main => {
            let state = el().px(8.0).py(2.0).radius(999.0).fill(if live { theme::ACCENT() } else { theme::SURFACE_2() })
                .child(label(if live { "Ao vivo" } else { "Próxima tela" }, 11.0, if live { theme::ON_ACCENT() } else { theme::DIM() }));
            let preset = matching(profile);
            let presets = SharePreset::ALL.into_iter().fold(row().w_full().gap(4.0), |line, p| {
                let picked = preset == Some(p);
                let tile = el().grow(1.0).py(8.0).center().radius(7.0).fill(theme::SURFACE_2()).hover_fill(theme::HOVER())
                    .border(1.0, if picked { theme::ACCENT() } else { theme::LINE() }).child(label(preset_name(p), 12.0, theme::TEXT()));
                line.child(theme::button(tile, Some(Message::SetProfile(p.profile()))))
            });
            body = body.gap(6.0).child(row().w_full().px(6.0).py(4.0).center_y().child(strong("Transmissão", 14.0, theme::TEXT()).grow(1.0)).child(state));
            if live && !shares.is_empty() {
                body = body.child(shares_list(shares, add));
            }
            body = body.child(presets);
            if preset.is_none() {
                body = body.child(label("Personalizado", 11.0, theme::DIM()));
            }
            let mut rows = col().w_full().gap(2.0);
            for field in Field::ALL {
                let value = field.current(profile).map_or("", |choice| choice.label);
                rows = rows.child(theme::menu_row(
                    row().gap(8.0).center_y().child(label(field.short(), 14.0, theme::TEXT()).grow(1.0)).child(label(value, 14.0, theme::DIM())).child(label("›", 14.0, theme::DIM())),
                    Message::ShareMenu(Some(Menu::Field(field))),
                ));
            }
            rows = rows.child(theme::menu_row(label(if live { "Trocar tela ou janela…" } else { "Escolher tela ou janela…" }, 14.0, theme::TEXT()), Message::OpenWizard));
            body = body.child(rows);
        }
        Menu::Field(field) => {
            let current = field.current(profile);
            body = body.child(theme::menu_row(row().gap(8.0).child(label("‹", 14.0, theme::DIM())).child(strong(field.title(), 14.0, theme::TEXT())), Message::ShareMenu(Some(Menu::Main))));
            for choice in field.choices() {
                body = body.child(theme::check_row(choice.label, 14.0, current == Some(*choice), Message::SetProfile(field.set(profile, choice.value))));
            }
        }
    }
    let note = el().px(8.0).pt(2.0).pb(4.0).child(label(note(live), 11.0, theme::FAINT()).wrap().shrink());
    theme::modal(col().w(290.0).padding(6.0).gap(6.0).child(body).child(note))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_edit_the_profile_and_presets_match_like_the_web() {
        let video = SharePreset::Video.profile();
        assert_eq!(summary(video), "30 fps · Nitidez · Bitrate auto");
        let custom = Field::Bitrate.set(Field::Fps.set(video, 15), 8_000_000);
        assert_eq!(matching(custom), None);
        assert_eq!(summary(custom), "Personalizado · 15 fps · Nitidez · 8 Mbps");
        assert_eq!(Field::Priority.set(video, 1).priority, SharePriority::Balanced);
        assert_eq!(Field::Bitrate.set(custom, 0).max_bitrate, None, "Automático clears the ceiling");
        assert_eq!(matching(Field::Priority.set(Field::Fps.set(video, 60), 2)), Some(SharePreset::Game));
        for field in Field::ALL {
            assert!(field.current(video).is_some(), "every preset value is in the lists");
        }
    }
}
