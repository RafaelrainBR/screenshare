//! Share wizard (proposal "Assistente A"): tabs for windows and screens over a grid of thumbnails,
//! the presets as pills with the advanced fields behind "Ajustes", and whether to send its audio.
use std::collections::HashMap;

use desktop_native::{
    ScreenAudioMode, ShareSource,
    sources::{Source, SourceKind},
    session::ScreenOptions,
    share::{SharePreset, ShareProfile},
};
use rune::{Color, El, ScrollSpec, col, el, row};

use super::theme::{self, label, strong};
use super::{icons, motion, profile};
use crate::app::{Message, Task};

pub struct Wizard {
    /// Screens first, then windows by title, as the web lists them.
    pub sources: Option<Vec<Source>>,
    /// None: the capture failed (usually a minimized window).
    pub thumbs: HashMap<String, Option<rune::Pixels>>,
    /// When each thumbnail arrived: it fades in instead of popping in.
    pub thumbs_at: HashMap<String, std::time::Instant>,
    pub selected: Option<Source>,
    pub audio: bool,
    /// A listing is in flight, so the 2 s refresh does not stack them.
    pub loading: bool,
    /// The open list (iced's pick_list): the preset, or one of the three fields.
    pub list: Option<List>,
    /// The tab picked by hand; otherwise the selection's kind decides.
    pub tab: Option<SourceKind>,
    /// "Adicionar tela ou janela": one more share next to the running ones.
    pub adding: bool,
    /// What is shared already: shown, but it cannot be picked again.
    pub busy: Vec<Source>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Preset,
    Field(profile::Field),
}

impl Wizard {
    pub fn open() -> Self {
        Self { sources: None, thumbs: HashMap::new(), thumbs_at: HashMap::new(), selected: None, audio: false, loading: true, list: None, tab: None, adding: false, busy: Vec::new() }
    }

    pub fn set_thumbnail(&mut self, id: String, pixels: Option<rune::Pixels>) {
        self.thumbs_at.entry(id.clone()).or_insert_with(std::time::Instant::now);
        self.thumbs.insert(id, pixels);
    }

    pub fn animating(&self) -> bool {
        self.thumbs_at.values().any(|at| motion::running(Some(*at), motion::ENTER))
    }
}

fn preset_label(preset: SharePreset) -> &'static str {
    match preset {
        SharePreset::Game => "Jogo · ação fluida, 60 fps",
        SharePreset::Video => "Vídeo · uso geral, imagem nítida, 30 fps",
        SharePreset::Text => "Código e texto · letras nítidas, 10 fps",
    }
}

/// Lists sources off the UI thread, skipping this app's own windows.
pub fn load_sources() -> Task {
    load_sources_into(Message::Sources)
}

/// A listing without our own windows, delivered as `message`.
pub fn load_sources_into(message: fn(Vec<Source>) -> Message) -> Task {
    Task::blocking(move || {
        let own = std::process::id();
        message(desktop_native::sources::enumerate().into_iter().filter(|s| s.pid != own || s.kind == SourceKind::Screen).collect())
    })
}

/// One task per tile; desktop-capture serializes the captures itself.
pub fn load_thumbnails(sources: &[Source]) -> Task {
    Task::batch(sources.iter().cloned().map(|source| {
        Task::blocking(move || {
            let pixels = desktop_native::sources::thumbnail(&source).map(|(width, height, rgba)| {
                let pixels = rune::Pixels::new();
                pixels.set(width, height, rgba);
                pixels
            });
            Message::Thumbnail(source.id, pixels)
        })
    }))
}

/// A tile's width: three in a row of the 720 px panel.
const TILE: f32 = 208.0;
const GAP: f32 = 12.0;

fn same(a: &Source, b: &Source) -> bool {
    a.id == b.id && a.pid == b.pid
}

impl Wizard {
    /// Takes a fresh listing and returns the sources that still need a thumbnail.
    /// A closed window disappears and can no longer be chosen.
    pub fn set_sources(&mut self, mut sources: Vec<Source>) -> Vec<Source> {
        self.loading = false;
        sources.sort_by_cached_key(|s| (s.kind != SourceKind::Screen, if s.kind == SourceKind::Screen { String::new() } else { s.title.to_lowercase() }));
        self.selected = self.selected.take().and_then(|picked| sources.iter().find(|s| same(s, &picked)).cloned()).filter(|picked| !self.is_busy(picked));
        let missing = sources.iter().filter(|s| !self.thumbs.contains_key(&s.id)).cloned().collect();
        self.sources = Some(sources);
        missing
    }

    pub fn is_busy(&self, source: &Source) -> bool {
        self.busy.iter().any(|busy| same(busy, source))
    }

    pub fn options(&self, profile: ShareProfile) -> Option<ScreenOptions> {
        let source = self.selected.as_ref().filter(|source| !self.is_busy(source))?;
        let (left, top, right, bottom) = source.rect;
        let height = (bottom - top).max(1) as u32;
        let window = source.kind == SourceKind::Window;
        Some(ScreenOptions {
            source: if window {
                ShareSource::Window { hwnd: source.hwnd, pid: source.pid }
            } else {
                ShareSource::Screen { left, top, width: (right - left).max(1) as u32, height }
            },
            profile,
            // The bitrate ceiling follows the source height, capped like the web presets at 1080p.
            height: height.min(1080),
            // Like nativeAudioMode in ScreenSharing.kt: a window sends its app, a screen the PC.
            audio_mode: match (self.audio, window) {
                (false, _) => ScreenAudioMode::None,
                (true, true) => ScreenAudioMode::Application,
                (true, false) => ScreenAudioMode::Computer,
            },
        })
    }

    pub fn select(&mut self, id: &str) {
        self.selected = self.sources.iter().flatten().find(|s| s.id == id && !self.is_busy(s)).cloned();
    }

    /// Arrow keys: move the selection through the tiles.
    pub fn step(&mut self, delta: isize) {
        let Some(sources) = &self.sources else { return };
        if sources.is_empty() {
            return;
        }
        let free: Vec<&Source> = sources.iter().filter(|s| !self.is_busy(s)).collect();
        if free.is_empty() {
            return;
        }
        let current = free.iter().position(|s| self.selected.as_ref().is_some_and(|picked| same(s, picked)));
        let next = match current {
            Some(i) => (i as isize + delta).rem_euclid(free.len() as isize) as usize,
            None => 0,
        };
        self.selected = Some(free[next].clone());
        self.tab = Some(free[next].kind);
    }

    /// The open tab: the one picked, else the selection's, else windows when there are any.
    pub fn tab(&self) -> SourceKind {
        let windows = self.sources.iter().flatten().any(|s| s.kind == SourceKind::Window);
        self.tab.or(self.selected.as_ref().map(|s| s.kind)).unwrap_or(if windows { SourceKind::Window } else { SourceKind::Screen })
    }

    /// Texts of setShareAudio in InterfaceHandlers.kt.
    fn audio_texts(&self) -> (&'static str, String) {
        match &self.selected {
            // The rule in shares::effective_audio, said before the pick.
            Some(_) if self.adding => ("Áudio", "Se uma tela já envia o som do computador, só ela envia. Duas janelas do mesmo app enviam o som uma vez.".into()),
            None => ("Áudio", "Escolha uma tela ou janela.".into()),
            Some(s) if s.kind == SourceKind::Screen => {
                ("Áudio do computador", "Sem o som do Discord, de outras chamadas (Teams, Zoom, WhatsApp…) e do próprio Screenshare.".into())
            }
            Some(s) => ("Áudio do aplicativo", format!("Enviar só o som de {}.", s.title)),
        }
    }

    /// updateSourceState in InterfaceHandlers.kt.
    fn state(&self) -> &'static str {
        match (&self.sources, &self.selected) {
            (None, _) => "Carregando telas e janelas…",
            (Some(sources), _) if sources.is_empty() => "Nenhuma tela ou janela disponível agora.",
            (_, None) => "Escolha o que você quer compartilhar.",
            _ => "",
        }
    }

    fn tile(&self, source: &Source) -> El {
        let preview = match self.thumbs.get(&source.id) {
            Some(Some(pixels)) => {
                let shown = self.thumbs_at.get(&source.id).map_or(1.0, |at| motion::progress(*at, motion::ENTER));
                el().w_full().h_full().pixels_fit(pixels, rune::SurfaceFit::Fit).opacity(shown)
            }
            Some(None) => el().w_full().h_full().center().child(label("Sem prévia (minimizada?)", 12.0, theme::FAINT())),
            None => el().w_full().h_full().center().child(label("Carregando prévia…", 12.0, theme::FAINT())),
        };
        let picked = self.selected.as_ref().is_some_and(|s| same(s, source));
        if self.is_busy(source) {
            let badge = el().px(8.0).py(3.0).radius(6.0).fill(theme::BG().alpha(0.9)).child(label("Já compartilhando", 11.0, theme::TEXT()));
            let tile = col()
                .key(format!("source-{}", source.id))
                .w(TILE)
                .padding(8.0)
                .gap(8.0)
                .radius(12.0)
                .fill(theme::SURFACE_2())
                .border(1.0, theme::LINE())
                .child(el().w_full().h(TILE * 0.56).radius(8.0).fill(theme::VIDEO()).clip_rounded(8.0).child(preview).child(badge.pin(Some(8.0), Some(8.0), None, None)))
                .child(label(source.title.as_str(), 13.0, theme::TEXT()).nowrap().truncate());
            return theme::button(tile, None).help("Isto já está sendo compartilhado.");
        }
        let mut tile = col()
            .key(format!("source-{}", source.id))
            .w(TILE)
            .padding(8.0)
            .gap(8.0)
            .radius(12.0)
            .fill(theme::SURFACE_2())
            .hover_fill(theme::HOVER())
            .press_scale(0.98)
            .child(el().w_full().h(TILE * 0.56).radius(8.0).fill(theme::VIDEO()).clip_rounded(8.0).child(preview))
            .child(label(source.title.as_str(), 13.0, theme::TEXT()).nowrap().truncate());
        tile = if picked {
            let check = el().size(22.0, 22.0).center().radius(11.0).fill(theme::ACCENT()).child(theme::icon(icons::CHECK, 13.0, theme::ON_ACCENT()));
            tile.border(2.0, theme::ACCENT()).child(check.pin(None, Some(14.0), Some(14.0), None))
        } else {
            tile.border(1.0, theme::LINE())
        };
        theme::button(tile, Some(Message::Pick(source.id.clone())))
    }

    /// iced's pick_list: the current value, and its options under it while `list` is open.
    fn pick(&self, list: List, current: Option<&str>, placeholder: &str, options: Vec<(&'static str, bool, Message)>) -> El {
        let open = self.list == Some(list);
        let (shown, color) = current.map_or((placeholder, theme::FAINT()), |c| (c, theme::TEXT()));
        let head = row()
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(theme::SURFACE_2())
            .hover_fill(theme::HOVER())
            .border(1.0, if open { theme::ACCENT() } else { theme::LINE() })
            .child(label(shown, 14.0, color).nowrap().truncate().grow(1.0).w(0.0).min_w(0.0))
            .child(label("▾", 12.0, theme::DIM()));
        let mut picker = col().w_full().gap(2.0).child(theme::button(head, Some(Message::WizardList((!open).then_some(list)))));
        if open {
            let items = options.into_iter().fold(col().w_full().padding(4.0).gap(2.0), |items, (caption, checked, message)| items.child(theme::check_row(caption, 13.0, checked, message)));
            picker = picker.child(theme::modal(items));
        }
        picker
    }

    /// `advanced`: the "Ajustes" fields are open.
    /// `border`: the yellow border around a shared window is on (Windows only).
    pub fn view(&self, profile: ShareProfile, advanced: bool, border: bool) -> El {
        let tab = self.tab();
        let count = |kind| self.sources.iter().flatten().filter(|s| s.kind == kind).count();
        let tabs = [(SourceKind::Window, "Janelas"), (SourceKind::Screen, "Telas")].into_iter().fold(row().w(280.0).padding(3.0).gap(3.0).radius(10.0).fill(theme::BG()), |line, (kind, caption)| {
            let on = kind == tab;
            let cell = el()
                .key(format!("tab-{caption}"))
                .grow(1.0)
                .w(0.0)
                .py(7.0)
                .center()
                .radius(7.0)
                .fill(if on { theme::SURFACE_2() } else { Color::TRANSPARENT })
                .hover_fill(if on { theme::SURFACE_2() } else { theme::HOVER() })
                .border(1.0, if on { theme::LINE_2() } else { Color::TRANSPARENT })
                .child(label(format!("{caption} · {}", count(kind)), 13.0, if on { theme::TEXT() } else { theme::DIM() }));
            line.child(theme::button(cell, Some(Message::WizardTab(kind))))
        });
        let refresh = theme::button(el().px(8.0).py(4.0).radius(6.0).hover_fill(theme::HOVER()).child(label("Atualizar", 13.0, theme::ACCENT())), Some(Message::RefreshSources(true)));
        let grid = self.sources.iter().flatten().filter(|s| s.kind == tab).fold(row().w_full().gap(GAP).flex_wrap(), |tiles, s| tiles.child(self.tile(s)));
        let state = self.state();

        // The presets as pills; none is lit once the fields were changed away from all of them.
        let matching = profile::matching(profile);
        let pills = SharePreset::ALL.into_iter().fold(row().gap(6.0), |line, preset| {
            let on = matching == Some(preset);
            let pill = el()
                .px(12.0)
                .py(7.0)
                .radius(16.0)
                .fill(if on { theme::ACCENT().alpha(0.15) } else { theme::SURFACE_2() })
                .hover_fill(if on { theme::ACCENT().alpha(0.22) } else { theme::HOVER() })
                .border(1.0, if on { theme::ACCENT() } else { theme::LINE() })
                .child(label(profile::preset_name(preset), 13.0, theme::TEXT()).nowrap());
            line.child(theme::button(pill, Some(Message::SetProfile(preset.profile()))).help(preset_label(preset)).help_above())
        });
        let tune = row().px(8.0).py(4.0).gap(4.0).center_y().radius(6.0).hover_fill(theme::HOVER()).child(label("Ajustes", 13.0, theme::ACCENT())).child(theme::icon(if advanced { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 13.0, theme::ACCENT()));
        let quality = row().w_full().gap(10.0).center_y().child(label("Qualidade", 13.0, theme::DIM()).w(76.0)).child(pills).child(el().grow(1.0)).child(theme::button(tune, Some(Message::ToggleAdvanced)));
        let mut settings = col().w_full().gap(10.0).child(quality);
        if advanced {
            let mut fields_box = col().w_full().gap(8.0).child(label(profile::summary(profile), 12.0, theme::DIM()));
            let fields = profile::Field::ALL.into_iter().fold(row().w_full().gap(8.0), |line, field| {
                let options = field.choices().iter().map(|choice| (choice.label, field.current(profile) == Some(*choice), Message::SetProfile(field.set(profile, choice.value)))).collect();
                let current = field.current(profile).map(|choice| choice.label);
                line.child(col().grow(1.0).w(0.0).gap(4.0).child(strong(field.title(), 12.0, theme::TEXT())).child(self.pick(List::Field(field), current, "", options)))
            });
            fields_box = fields_box.child(fields);
            if profile.max_bitrate.is_some() {
                fields_box = fields_box.child(label("Acima do seu upload, a imagem trava para todos.", 11.0, theme::DIM()));
            }
            fields_box = fields_box.child(label(profile::LIVE_NOTE, 11.0, theme::DIM()).wrap().shrink());
            // The "compartilhando" indicator people can opt into; off by default, as they asked.
            if cfg!(windows) {
                let tick = el().size(16.0, 16.0).center().radius(4.0).border(1.0, if border { theme::ACCENT() } else { theme::LINE() }).fill(if border { theme::ACCENT() } else { theme::BG() });
                let check = row().gap(8.0).center_y().child(tick.child(label(if border { "✓" } else { "" }, 12.0, theme::ON_ACCENT()))).child(label("Mostrar uma borda na janela compartilhada", 12.0, theme::TEXT()));
                fields_box = fields_box.child(theme::button(check, Some(Message::ToggleShareBorder)));
            }
            settings = settings.child(fields_box.padding(12.0).radius(10.0).fill(theme::BG()));
        }

        let (audio_title, audio_desc) = self.audio_texts();
        let audio = row()
            .w_full()
            .py(4.0)
            .gap(10.0)
            .center_y()
            .child(theme::icon(icons::OUTPUT, 18.0, theme::DIM()))
            .child(col().grow(1.0).w(0.0).gap(1.0).child(label(audio_title, 14.0, theme::TEXT())).child(label(audio_desc, 12.0, theme::FAINT()).wrap().shrink()))
            .child(theme::switch(self.audio));
        settings = settings.child(theme::button(audio, Some(Message::ToggleShareAudio)));

        let verb = if self.adding { "Adicionar" } else { "Compartilhar" };
        let go = self.selected.as_ref().map_or(verb.to_owned(), |s| format!("{verb} {}", s.title));
        let actions = row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(label("Setas escolhem · A áudio · P preset · Enter compartilha", 11.0, theme::FAINT()).nowrap().truncate().grow(1.0).w(0.0))
            .child(theme::secondary("Cancelar", theme::ACCENT(), Message::CloseWizard))
            .child(theme::primary(&go, self.options(profile).is_some().then_some(Message::StartShare)).max_w(300.0));
        let close = theme::button(el().size(32.0, 32.0).center().radius(8.0).hover_fill(theme::HOVER()).child(theme::icon(&["M6 6l12 12M18 6 6 18"], 18.0, theme::DIM())), Some(Message::CloseWizard)).help("Cancelar · Esc");
        let mut body = col().w_full().gap(10.0).child(grid);
        if !state.is_empty() {
            body = body.child(label(state, 12.0, theme::DIM()));
        }
        col()
            .w_full()
            .h_full()
            .gap(16.0)
            .child(row().w_full().center_y().child(strong("O que você quer mostrar?", 20.0, theme::TEXT()).grow(1.0)).child(close))
            .child(row().w_full().gap(8.0).center_y().child(tabs).child(el().grow(1.0)).child(refresh))
            .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body))
            .child(theme::rule())
            .child(settings)
            .child(actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(id: &str, kind: SourceKind, rect: (i32, i32, i32, i32)) -> Source {
        Source { id: id.into(), title: id.into(), hwnd: 42, pid: 7, rect, kind }
    }

    fn wizard() -> Wizard {
        let mut w = Wizard::open();
        w.set_sources(vec![source("window", SourceKind::Window, (10, 20, 970, 560)), source("screen", SourceKind::Screen, (-1920, 0, 0, 1440))]);
        w
    }

    #[test]
    fn maps_sources_to_screen_options() {
        let mut w = wizard();
        assert!(w.options(SharePreset::Video.profile()).is_none(), "nothing picked yet");
        w.step(1);
        let screen = w.options(SharePreset::Video.profile()).unwrap();
        assert_eq!(screen.source, ShareSource::Screen { left: -1920, top: 0, width: 1920, height: 1440 }, "screens come first");
        assert_eq!(screen.height, 1080, "bitrate height capped at 1080p");
        w.step(1);
        let window = w.options(SharePreset::Text.profile()).unwrap();
        assert_eq!(window.source, ShareSource::Window { hwnd: 42, pid: 7 });
        assert_eq!((window.height, window.profile), (540, SharePreset::Text.profile()));
    }

    #[test]
    fn audio_switch_follows_the_source_kind() {
        let mut w = wizard();
        w.audio = true;
        w.step(1);
        assert_eq!(w.options(SharePreset::Video.profile()).unwrap().audio_mode, ScreenAudioMode::Computer);
        w.step(1);
        assert_eq!(w.options(SharePreset::Video.profile()).unwrap().audio_mode, ScreenAudioMode::Application);
        w.audio = false;
        assert_eq!(w.options(SharePreset::Video.profile()).unwrap().audio_mode, ScreenAudioMode::None);
    }

    #[test]
    fn adding_skips_what_is_shared_already() {
        let mut w = wizard();
        w.adding = true;
        w.busy = vec![source("window", SourceKind::Window, (0, 0, 1, 1))];
        w.select("window");
        assert!(w.selected.is_none() && w.options(SharePreset::Video.profile()).is_none());
        w.step(1);
        w.step(1);
        assert_eq!(w.selected.as_ref().map(|s| s.id.as_str()), Some("screen"), "the arrows pass over it");
    }

    #[test]
    fn the_tab_follows_the_selection_until_picked() {
        let mut w = wizard();
        assert_eq!(w.tab(), SourceKind::Window, "windows first when there are any");
        w.step(1);
        assert_eq!(w.tab(), SourceKind::Screen);
        w.tab = Some(SourceKind::Window);
        assert_eq!(w.tab(), SourceKind::Window);
    }

    #[test]
    fn refresh_keeps_the_pick_and_only_new_sources_need_thumbnails() {
        let mut w = wizard();
        w.select("window");
        w.thumbs.insert("screen".into(), None);
        w.thumbs.insert("window".into(), None);
        let fresh = w.set_sources(vec![source("screen", SourceKind::Screen, (0, 0, 1, 1)), source("window", SourceKind::Window, (0, 0, 1, 1)), source("new", SourceKind::Window, (0, 0, 1, 1))]);
        assert_eq!(fresh.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["new"]);
        assert_eq!(w.selected.as_ref().map(|s| s.id.as_str()), Some("window"));
        w.set_sources(vec![source("screen", SourceKind::Screen, (0, 0, 1, 1))]);
        assert!(w.selected.is_none(), "a closed window can no longer be chosen");
    }
}
