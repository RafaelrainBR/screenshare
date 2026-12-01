//! The compact tray panel (index.html #tray-panel, body.compact-tray; desktop-native/src/ui/panel.rs):
//! the room at a glance, media toggles, the next share's preset, who is in, and a way into the
//! full window.
use desktop_native::share::SharePreset;
use rune::{Color, El, ScrollSpec, col, el, row, text};

use super::theme::{self, label, strong};
use super::{icons, profile, room};
use crate::app::{App, Message, camera_on, sharing, volume};
use crate::tray::Action;

/// Tauri's present_window size for the compact mode.
pub const SIZE: (f32, f32) = (430.0, 660.0);

#[derive(Clone, Copy)]
enum Tone {
    Plain,
    /// .btn-primary
    Primary,
    /// aria-pressed: border and glyph in this colour.
    Live(fn() -> Color),
    /// A muted toggle: red glyph only.
    Off,
    /// .btn-error
    Danger,
}

impl Tone {
    fn glyph(self) -> Color {
        match self {
            Tone::Plain => theme::TEXT(),
            Tone::Primary => theme::ON_ACCENT(),
            Tone::Live(color) => color(),
            Tone::Off | Tone::Danger => theme::RED(),
        }
    }
}

/// .btn with the tray-media states; disabled buttons fade like .btn:disabled.
fn btn(content: El, tone: Tone, press: Option<Message>) -> El {
    let (fill, hover, border) = match tone {
        Tone::Primary => (theme::ACCENT(), theme::ACCENT_HOVER(), theme::ACCENT()),
        Tone::Live(color) => (theme::SURFACE_2(), theme::HOVER(), color()),
        Tone::Danger => (theme::SURFACE_2(), theme::HOVER(), theme::RED_LINE()),
        Tone::Plain | Tone::Off => (theme::SURFACE_2(), theme::HOVER(), theme::LINE()),
    };
    theme::button(content.radius(7.0).fill(fill).hover_fill(hover).border(1.0, border), press)
}

fn media_icon(paths: &[&str], tone: Tone, press: Option<Message>) -> El {
    btn(el().grow(1.0).w(0.0).py(11.0).center().child(theme::icon(paths, 20.0, tone.glyph())), tone, press)
}

pub fn view(app: &App) -> El {
    let view = &app.view;
    let in_room = app.running.is_some();
    let connected = view.local_socket_id.is_some();
    let sharing = sharing(view);
    let camera = camera_on(view);

    // .tray-header
    let room_name = if in_room { app.room.text.clone() } else { "Nenhuma sala".into() };
    let count = el().px(8.0).py(4.0).radius(6.0).border(1.0, theme::LINE()).child(label(format!("{} participantes", view.participants.len()), 11.0, theme::DIM()));
    let header = row()
        .w_full()
        .center_y()
        .child(col().grow(1.0).w(0.0).gap(3.0).child(text("SALA").font(theme::mono(10.0, 400.0)).color(theme::DIM())).child(text(room_name).font(theme::mono(16.0, 700.0)).color(theme::TEXT()).nowrap().truncate()))
        .child(count);
    let mut panel = col().w_full().h_full().padding(16.0).gap(12.0).fill(theme::SURFACE()).border(1.0, theme::LINE()).child(header);

    // #tray-connection-status: hidden once connected, like .sr-only.
    if !connected {
        let (status, color) = if in_room { room::status(app) } else { ("Entre em uma sala para usar a mídia.".into(), theme::DIM()) };
        let status = if status.is_empty() { "Conectando à sala…".into() } else { status };
        panel = panel.child(label(status, 11.0, color));
    }

    // .tray-media: the share on its own line, then mic, camera and sound.
    let screen_tone = if sharing { Tone::Live(theme::RED) } else { Tone::Primary };
    let screen = row()
        .w_full()
        .py(11.0)
        .gap(9.0)
        .center()
        .child(theme::icon(if sharing { icons::STOP_SCREEN } else { icons::SCREEN }, 20.0, screen_tone.glyph()))
        .child(strong(if sharing { "Parar compartilhamento" } else { "Compartilhar tela" }, 14.0, screen_tone.glyph()));
    let screen = btn(screen, screen_tone, connected.then_some(Message::Tray(Action::Screen)));
    let mic = view.microphone_enabled;
    let muted_output = !view.output_enabled;
    let toggles = row()
        .w_full()
        .gap(8.0)
        .child(media_icon(if mic { icons::MIC } else { icons::MIC_OFF }, if mic { Tone::Live(theme::GREEN) } else { Tone::Off }, connected.then_some(Message::Tray(Action::Mic))))
        .child(media_icon(if camera { icons::CAMERA_ON } else { icons::CAMERA_OFF }, if camera { Tone::Live(theme::GREEN) } else { Tone::Off }, connected.then_some(Message::Tray(Action::Camera))))
        .child(media_icon(if muted_output { icons::OUTPUT_OFF } else { icons::OUTPUT }, if muted_output { Tone::Live(theme::RED) } else { Tone::Plain }, Some(Message::Tray(Action::Output))));
    panel = panel.child(col().w_full().gap(8.0).child(screen).child(toggles));

    // .tray-quality-section: the native capture keeps the source size, so the presets stand in for 720p/1080p/4K.
    let chosen = profile::matching(app.profile);
    let presets = SharePreset::ALL.into_iter().fold(row().w_full().gap(4.0).padding(3.0).radius(9.0).fill(theme::BG()).border(1.0, theme::LINE()), |line, preset| {
        let on = chosen == Some(preset);
        let segment = el()
            .grow(1.0)
            .w(0.0)
            .py(7.0)
            .center()
            .radius(7.0)
            .fill(if on { theme::SURFACE_2() } else { Color::TRANSPARENT })
            .hover_fill(if on { theme::SURFACE_2() } else { theme::HOVER() })
            .border(1.0, if on { theme::LINE() } else { Color::TRANSPARENT })
            .child(label(profile::preset_name(preset), 13.0, if on { theme::TEXT() } else { theme::DIM() }));
        line.child(theme::button(segment, Some(Message::SetProfile(preset.profile()))))
    });
    let more = row().w_full().px(2.0).py(8.0).center_y().child(label("Mais opções", 12.0, theme::DIM()).grow(1.0)).child(theme::icon(icons::CHEVRON_RIGHT, 14.0, theme::DIM()));
    let more = theme::button(more, connected.then_some(Message::PanelOptions));
    panel = panel.child(col().w_full().gap(8.0).child(label("Qualidade da próxima tela", 12.0, theme::DIM())).child(presets).child(more));

    // .tray-participants
    if view.participants.is_empty() {
        panel = panel.child(el().grow(1.0));
    } else {
        let local = view.local_socket_id.as_deref();
        let mut people = col().w_full();
        for p in &view.participants {
            let me = Some(p.socket_id.as_str()) == local;
            let speaking = view.speaking.contains(&p.socket_id);
            let avatar = el().size(30.0, 30.0).center().radius(15.0).fill(theme::SURFACE_2()).border(2.0, if speaking { theme::GREEN() } else { Color::TRANSPARENT }).child(strong(room::initials(&p.username), 12.0, theme::TEXT()));
            let name = if me { format!("{} (Você)", p.username) } else { p.username.clone() };
            let screen = view.screen_sharers.contains(&p.socket_id);
            let camera = view.camera_sharers.contains(&p.socket_id);
            let mut glyphs = row().gap(8.0).center_y();
            if screen {
                glyphs = glyphs.child(theme::icon(icons::SCREEN, 16.0, theme::DIM()));
            }
            if camera {
                glyphs = glyphs.child(theme::icon(icons::CAMERA_ON, 16.0, theme::DIM()));
            }
            let mic_color = if p.is_muted { theme::RED() } else if speaking { theme::GREEN() } else { theme::DIM() };
            glyphs = glyphs.child(theme::icon(if p.is_muted { icons::MIC_OFF } else { icons::MIC }, 16.0, mic_color));
            let line = row().w_full().gap(10.0).center_y().child(avatar).child(label(name, 14.0, theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0).min_w(0.0)).child(glyphs);
            let mut item = col().w_full().py(7.0).gap(6.0).child(line);
            // .tray-user-volume: the voice volume for someone else, under the name.
            if !me {
                let owner = p.socket_id.clone();
                let level = volume(app, &p.socket_id, false);
                let slider = theme::slider(level, None, move |app, value, tx| crate::dispatch(app, Message::Volume(owner.clone(), false, value), tx));
                item = item.child(row().w_full().gap(8.0).center_y().child(el().w(30.0)).child(theme::icon(icons::OUTPUT, 16.0, theme::DIM())).child(el().grow(1.0).w(0.0).child(slider)));
            }
            // .tray-view-actions: open the full window on that video.
            if !me && (screen || camera) {
                let ghost = |caption: &str, press: Message| theme::button(el().px(9.0).py(6.0).radius(7.0).hover_fill(theme::HOVER()).border(1.0, theme::LINE()).child(label(caption, 11.0, theme::DIM())), Some(press));
                let mut views = row().gap(6.0).child(el().w(30.0));
                if screen {
                    views = views.child(ghost("Visualizar tela", Message::ViewTile((p.socket_id.clone(), false))));
                }
                if camera {
                    views = views.child(ghost("Visualizar câmera", Message::ViewTile((p.socket_id.clone(), true))));
                }
                item = item.child(views);
            }
            people = people.child(item);
        }
        panel = panel
            .child(theme::rule())
            .child(col().w_full().grow(1.0).min_h(0.0).gap(6.0).child(label("Participantes", 12.0, theme::DIM())).child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(people)));
    }

    // .tray-footer
    let open = row().grow(1.0).w(0.0).py(10.0).px(6.0).gap(6.0).center().child(theme::icon(icons::OPEN, 17.0, theme::TEXT())).child(strong("Abrir sala", 13.0, theme::TEXT()));
    let leave = el().size(44.0, 38.0).center().child(theme::icon(icons::LEAVE, 17.0, theme::RED()));
    panel
        .child(theme::rule())
        .child(row().w_full().gap(6.0).child(btn(open, Tone::Plain, Some(Message::Tray(Action::Open)))).child(btn(leave, Tone::Danger, in_room.then_some(Message::Tray(Action::Leave)))))
}

/// tray_window_position in the Tauri app: right-aligned with the icon, above it when the tray is in
/// the lower half, kept inside the work area. All values physical: (x, y, width, height).
pub fn position(tray: (f64, f64, f64, f64), window: (f64, f64), area: (f64, f64, f64, f64)) -> (f64, f64) {
    let x = (tray.0 + tray.2 - window.0).clamp(area.0, area.0 + (area.2 - window.0).max(0.0));
    let y = if tray.1 >= area.1 + area.3 / 2.0 { tray.1 - window.1 } else { tray.1 + tray.3 }.clamp(area.1, area.1 + (area.3 - window.1).max(0.0));
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::position;

    // The Tauri app's cases (tray_window_position).
    #[test]
    fn the_panel_sits_by_the_tray_inside_the_work_area() {
        assert_eq!(position((600.0, 450.0, 20.0, 20.0), (700.0, 680.0), (0.0, 0.0, 640.0, 480.0)), (0.0, 0.0));
        assert_eq!(position((-30.0, 1040.0, 20.0, 40.0), (430.0, 660.0), (-1920.0, 0.0, 1920.0, 1040.0)), (-440.0, 380.0));
        assert_eq!(position((-1900.0, 0.0, 20.0, 30.0), (430.0, 660.0), (-1920.0, 30.0, 1920.0, 1050.0)), (-1920.0, 30.0));
        assert_eq!(position((1800.0, 1050.0, 24.0, 30.0), (430.0, 660.0), (0.0, 0.0, 1920.0, 1040.0)), (1394.0, 380.0));
    }
}
