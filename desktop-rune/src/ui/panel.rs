//! The compact tray panel (proposal "Painel B2"): the room at a glance, sharing, the next share's
//! preset, media toggles, who is on the air, who is in with their volume, and a way into the
//! full window.
use desktop_native::share::SharePreset;
use rune::{Color, El, ScrollSpec, col, el, row, text};

use super::theme::{self, label, strong};
use super::{icons, profile, room};
use crate::app::{App, Message, camera_on, sharing, volume};
use crate::tray::Action;

/// Tauri's present_window size for the compact mode.
pub const SIZE: (f32, f32) = (430.0, 660.0);

/// A square toggle: red tint and glyph while off.
fn toggle(paths: &[&str], off: bool, hint: &str, press: Option<Message>) -> El {
    let (fill, hover, glyph) = if off { (theme::RED().alpha(0.14), theme::RED().alpha(0.22), theme::RED()) } else { (theme::SURFACE_2(), theme::HOVER(), theme::TEXT()) };
    theme::button(el().grow(1.0).w(0.0).h(44.0).center().radius(12.0).fill(fill).hover_fill(hover).child(theme::icon(paths, 19.0, glyph)), press).help(hint)
}

fn avatar(name: &str, size: f32, speaking: bool) -> El {
    let circle = el().size(size, size).center().radius(size / 2.0).fill(theme::hue(name)).child(strong(room::initials(name), size * 0.38, Color::WHITE));
    if speaking { circle.border(2.0, theme::GREEN()) } else { circle }
}

/// Proposal "Painel B2": the room on top, sharing as the main action, the next share's quality, the
/// toggles, who is on the air (with a way to watch), and everyone with their mic and volume.
pub fn view(app: &App) -> El {
    let view = &app.view;
    let in_room = app.running.is_some();
    let connected = view.local_socket_id.is_some();
    let sharing = sharing(view);
    let camera = camera_on(view);
    let local = view.local_socket_id.as_deref();

    let room_name = if in_room { app.room.text.clone() } else { "Nenhuma sala".into() };
    let count = row().gap(6.0).center_y().child(el().size(8.0, 8.0).radius(4.0).fill(if connected { theme::GREEN() } else { theme::FAINT() })).child(label(format!("{} na sala", view.participants.len()), 12.0, theme::DIM()));
    let copy = theme::button(el().size(32.0, 32.0).center().radius(8.0).hover_fill(theme::HOVER()).child(theme::icon(icons::COPY, 16.0, theme::DIM())), in_room.then_some(Message::CopyRoom)).help("Copiar link da sala");
    let header = row().w_full().center_y().child(col().grow(1.0).w(0.0).gap(3.0).child(text(room_name).font(theme::mono(17.0, 600.0)).color(theme::TEXT()).nowrap().truncate()).child(count)).child(copy);
    let mut panel = col().w_full().h_full().padding(18.0).gap(12.0).fill(theme::SURFACE()).border(1.0, theme::LINE()).child(header);

    // #tray-connection-status: hidden once connected.
    if !connected {
        let (status, color) = if in_room { room::status(app) } else { ("Entre em uma sala para usar a mídia.".into(), theme::DIM()) };
        let status = if status.is_empty() { "Conectando à sala…".into() } else { status };
        panel = panel.child(label(status, 11.0, color));
    }

    let (glyph, caption) = if sharing { (theme::RED(), "Parar compartilhamento") } else { (theme::ON_ACCENT(), "Compartilhar tela") };
    let share = row()
        .w_full()
        .py(14.0)
        .gap(10.0)
        .center()
        .radius(14.0)
        .fill(if sharing { theme::RED().alpha(0.14) } else { theme::ACCENT() })
        .hover_fill(if sharing { theme::RED().alpha(0.22) } else { theme::ACCENT_HOVER() })
        .child(theme::icon(if sharing { icons::STOP_SCREEN } else { icons::SCREEN }, 21.0, glyph))
        .child(strong(caption, 15.0, glyph));
    panel = panel.child(theme::button(share, connected.then_some(Message::Tray(Action::Screen))));

    // The native capture keeps the source size, so the presets stand in for 720p/1080p/4K.
    let chosen = profile::matching(app.profile);
    let presets = SharePreset::ALL.into_iter().fold(row().grow(1.0).w(0.0).gap(3.0).padding(3.0).radius(10.0).fill(theme::BG()), |line, preset| {
        let on = chosen == Some(preset);
        let segment = el()
            .grow(1.0)
            .w(0.0)
            .py(7.0)
            .center()
            .radius(7.0)
            .fill(if on { theme::SURFACE_2() } else { Color::TRANSPARENT })
            .hover_fill(if on { theme::SURFACE_2() } else { theme::HOVER() })
            .border(1.0, if on { theme::LINE_2() } else { Color::TRANSPARENT })
            .child(label(profile::preset_name(preset), 12.0, if on { theme::TEXT() } else { theme::DIM() }).nowrap());
        line.child(theme::button(segment, Some(Message::SetProfile(preset.profile()))))
    });
    let more = theme::button(el().size(30.0, 30.0).center().radius(8.0).hover_fill(theme::HOVER()).child(theme::icon(icons::CHEVRON_RIGHT, 15.0, theme::DIM())), connected.then_some(Message::PanelOptions)).help("Mais opções");
    panel = panel.child(row().w_full().gap(8.0).center_y().child(label("Qualidade", 12.0, theme::DIM())).child(presets).child(more));

    let mic = view.microphone_enabled;
    let output = view.output_enabled;
    let toggles = row()
        .w_full()
        .gap(8.0)
        .child(toggle(if mic { icons::MIC } else { icons::MIC_OFF }, !mic, if mic { "Silenciar microfone" } else { "Ativar microfone" }, connected.then_some(Message::Tray(Action::Mic))))
        .child(toggle(if camera { icons::CAMERA_ON } else { icons::CAMERA_OFF }, !camera, if camera { "Desligar câmera" } else { "Ligar câmera" }, connected.then_some(Message::Tray(Action::Camera))))
        .child(toggle(if output { icons::OUTPUT } else { icons::OUTPUT_OFF }, !output, if output { "Silenciar saída de áudio" } else { "Ativar saída de áudio" }, Some(Message::Tray(Action::Output))));
    panel = panel.child(toggles);

    // Who is on the air, each with a way to watch in the full window.
    let mut live = col().w_full().gap(8.0);
    let mut anyone = false;
    for p in view.participants.iter().filter(|p| Some(p.socket_id.as_str()) != local) {
        for (camera, shared) in [(false, view.screen_sharers.contains(&p.socket_id)), (true, view.camera_sharers.contains(&p.socket_id))] {
            if !shared {
                continue;
            }
            anyone = true;
            let watch = theme::button(el().px(12.0).py(7.0).radius(8.0).fill(theme::SURFACE_2()).hover_fill(theme::HOVER()).child(label("Assistir", 13.0, theme::TEXT())), Some(Message::ViewTile((p.socket_id.clone(), camera))));
            let what = if camera { "com a câmera ligada" } else { "compartilhando a tela" };
            live = live.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(12.0)
                    .fill(theme::GREEN().alpha(0.1))
                    .border(1.0, theme::GREEN().alpha(0.4))
                    .child(avatar(&p.username, 34.0, false))
                    .child(col().grow(1.0).w(0.0).gap(1.0).child(strong(p.username.as_str(), 13.0, theme::TEXT()).nowrap().truncate()).child(label(what, 12.0, theme::GREEN())))
                    .child(watch),
            );
        }
    }
    panel = panel.child(theme::rule());
    if anyone {
        panel = panel.child(live);
    }

    // Everyone: avatar with the speaking ring, what they share, the mic, and the volume for others.
    let mut ordered: Vec<_> = view.participants.iter().collect();
    ordered.sort_by_key(|p| Some(p.socket_id.as_str()) != local);
    let mut people = col().w_full().gap(2.0);
    for p in ordered {
        let me = Some(p.socket_id.as_str()) == local;
        let speaking = view.speaking.contains(&p.socket_id);
        let mut glyphs = row().gap(6.0).center_y();
        if view.screen_sharers.contains(&p.socket_id) {
            glyphs = glyphs.child(theme::icon(icons::SCREEN, 15.0, theme::GREEN()));
        }
        if view.camera_sharers.contains(&p.socket_id) {
            glyphs = glyphs.child(theme::icon(icons::CAMERA_ON, 15.0, theme::GREEN()));
        }
        let mic_color = if p.is_muted { theme::RED() } else if speaking { theme::GREEN() } else { theme::DIM() };
        glyphs = glyphs.child(theme::icon(if p.is_muted { icons::MIC_OFF } else { icons::MIC }, 15.0, mic_color));
        let name = label(if me { "Você".to_owned() } else { p.username.clone() }, 13.0, theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0).min_w(0.0);
        let mut line = row().w_full().py(5.0).gap(10.0).center_y().child(avatar(&p.username, 30.0, speaking)).child(name).child(glyphs);
        if !me {
            let owner = p.socket_id.clone();
            let level = volume(app, &p.socket_id, false);
            line = line.child(theme::slider(level, Some(96.0), move |app, value, tx| crate::dispatch(app, Message::Volume(owner.clone(), false, value), tx)).help(format!("Volume: {level}%")));
        }
        people = people.child(line);
    }
    if view.participants.is_empty() {
        panel = panel.child(el().grow(1.0));
    } else {
        panel = panel.child(col().w_full().grow(1.0).min_h(0.0).gap(6.0).child(label("Na sala", 12.0, theme::FAINT())).child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(people)));
    }

    let open = row().grow(1.0).w(0.0).h(44.0).gap(8.0).center().radius(12.0).fill(theme::SURFACE_2()).hover_fill(theme::HOVER()).child(theme::icon(icons::OPEN, 17.0, theme::TEXT())).child(strong("Abrir a sala", 13.0, theme::TEXT()));
    let leave = el().size(44.0, 44.0).center().radius(22.0).fill(theme::DANGER()).hover_fill(theme::RED_LINE()).child(theme::icon(icons::LEAVE, 18.0, Color::WHITE));
    panel.child(row().w_full().gap(8.0).child(theme::button(open, Some(Message::Tray(Action::Open)))).child(theme::button(leave, in_room.then_some(Message::Tray(Action::Leave))).help("Sair da sala")))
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
