//! The room dock as the web .dock (desktop-native/src/ui/dock.rs): status on the left, icon tools in
//! the middle (share | camera, microphone, sound), each with a chevron opening its picker above it,
//! and leave on the right.
use rune::{El, col, el, row};

use super::theme::{self, label, strong};
use super::{icons, motion, profile, room};
use crate::app::{App, Message, camera_on, sharing};

/// The chevron menus (web .device-picker): one device list each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picker {
    Camera,
    Microphone,
    Output,
}

// Web --control-size, the chevron width, the dock gap and the separator.
const CONTROL: f32 = 42.0;
const CHEVRON: f32 = 24.0;
const GAP: f32 = 13.0;
const GROUP: f32 = CONTROL + CHEVRON;
/// Left edge of each tool group from the start of the tools: share, separator, camera, mic, sound.
const SHARE_X: f32 = 0.0;
const CAMERA_X: f32 = GROUP + GAP + 1.0 + GAP;
const MIC_X: f32 = CAMERA_X + GROUP + GAP;
const OUTPUT_X: f32 = MIC_X + GROUP + GAP;
const TOOLS: f32 = OUTPUT_X + GROUP;
/// The dock's side padding and its height under the line, as laid out in room::view (.dock).
const OUTER: f32 = 12.0;
const DOCK_HEIGHT: f32 = 64.0;

#[derive(Clone, Copy)]
enum Tone {
    Plain,
    /// .muted: a red glyph on the usual background.
    Muted,
    /// .btn-error: red glyph and red border.
    Danger,
}

/// How far the icon of dock state `index` (sharing, camera, microphone) is into its pop, 0 to 1.
fn popped(app: &App, index: usize) -> f32 {
    app.dock_icons[index].1.map_or(1.0, |at| motion::progress(at, motion::ICON))
}

/// An icon button with its hint (the web title), and a chevron on its right when it has a picker.
/// A new icon grows from 85% as it fades in, like the web .icon-in; a press shrinks it to 94%.
fn tool(key: &str, paths: &[&str], tone: Tone, hint: &str, press: Message, picker: Option<(&str, Message)>, pop: f32) -> El {
    let border = if matches!(tone, Tone::Danger) { theme::RED_LINE() } else { theme::LINE() };
    let glyph = if matches!(tone, Tone::Plain) { theme::TEXT() } else { theme::RED() };
    let corners = if picker.is_some() { [10.0, 0.0, 0.0, 10.0] } else { [10.0; 4] };
    let main = el()
        .key(key)
        .size(CONTROL, CONTROL)
        .center()
        .corners(corners)
        .fill(theme::SURFACE_2())
        .hover_fill(theme::HOVER())
        .border(1.0, border)
        .press_scale(0.94)
        .child(theme::icon(paths, 20.0 * (0.85 + 0.15 * pop), glyph.alpha(pop)));
    let mut group = row().child(theme::button(main, Some(press)).help(hint).help_above());
    if let Some((hint, press)) = picker {
        let chevron = el()
            .key(format!("{key}-picker"))
            .size(CHEVRON, CONTROL)
            .center()
            .corners([0.0, 10.0, 10.0, 0.0])
            .fill(theme::SURFACE_2())
            .hover_fill(theme::HOVER())
            .border(1.0, theme::LINE())
            .press_scale(0.94)
            .child(theme::icon(icons::CHEVRON_DOWN, 12.0, theme::TEXT()));
        group = group.child(theme::button(chevron, Some(press)).help(hint).help_above());
    }
    group
}

fn toggle_picker(app: &App, picker: Picker) -> Message {
    Message::DevicePicker((app.device_picker != Some(picker)).then_some(picker))
}

pub fn view(app: &App) -> El {
    let view = &app.view;
    let sharing = sharing(view);
    let camera = camera_on(view);
    // The share chevron opens the transmission menu (#share-picker), live while sharing.
    let settings = Some(("Ajustes da transmissão · F5", Message::ShareMenu(app.share_menu.is_none().then_some(profile::Menu::Main))));
    let share = if sharing {
        tool("share", icons::STOP_SCREEN, Tone::Danger, "Parar compartilhamento · F4", Message::StopShare, settings, popped(app, 0))
    } else {
        tool("share", icons::SCREEN, Tone::Plain, "Compartilhar tela · F4", Message::OpenWizard, settings, popped(app, 0))
    };
    let mic = view.microphone_enabled;
    let output = view.output_enabled;
    let tools = row()
        .gap(GAP)
        .center_y()
        .child(share)
        .child(el().w(1.0).h(25.0).fill(theme::LINE()))
        .child(tool(
            "camera",
            if camera { icons::CAMERA_ON } else { icons::CAMERA_OFF },
            if camera { Tone::Plain } else { Tone::Muted },
            if camera { "Desligar câmera · F6" } else { "Ligar câmera · F6" },
            Message::ToggleCamera,
            Some(("Escolher câmera", toggle_picker(app, Picker::Camera))),
            popped(app, 1),
        ))
        .child(tool(
            "mic",
            if mic { icons::MIC } else { icons::MIC_OFF },
            if mic { Tone::Plain } else { Tone::Muted },
            if mic { "Silenciar microfone · F2" } else { "Ativar microfone · F2" },
            Message::ToggleMic,
            Some(("Escolher microfone", toggle_picker(app, Picker::Microphone))),
            popped(app, 2),
        ))
        .child(tool(
            "output",
            if output { icons::OUTPUT } else { icons::OUTPUT_OFF },
            if output { Tone::Plain } else { Tone::Muted },
            if output { "Silenciar saída de áudio · F3" } else { "Ativar saída de áudio · F3" },
            Message::ToggleOutput,
            Some(("Escolher saída de áudio", toggle_picker(app, Picker::Output))),
            1.0,
        ));
    let leave = tool("leave", icons::LEAVE, Tone::Danger, "Sair ou trocar de sala", Message::Leave, None, 1.0);
    // .dock-status: only while something is wrong, ellipsized on the left.
    let (status, color) = room::status(app);
    // A dot pulses while it is still trying ("…"), not beside a final error, like the web .connecting.
    let trying = status.ends_with('…');
    let mut left = row().w(0.0).min_w(0.0).grow(1.0).gap(6.0).center_y();
    if trying {
        left = left.child(label("●", 8.0, color.alpha(motion::pulse())));
    }
    left = left.child(label(status, 11.0, color).nowrap().truncate_head());
    row()
        .w_full()
        .gap(GAP)
        .center_y()
        .child(left)
        .child(tools)
        .child(row().w(0.0).min_w(0.0).grow(1.0).justify_end().child(leave))
}

/// #share-menu-main and .picker-panel open above their tool group, like the web's popovers.
/// Positions follow the dock's fixed widths, centered in the window as the web grid centers them.
pub fn popover(app: &App) -> Option<El> {
    let (group_x, width, close) = match (app.share_menu, app.device_picker) {
        (Some(_), _) => (SHARE_X, 290.0, Message::ShareMenu(None)),
        (None, Some(Picker::Camera)) => (CAMERA_X, PICKER_W, Message::DevicePicker(None)),
        (None, Some(Picker::Microphone)) => (MIC_X, PICKER_W, Message::DevicePicker(None)),
        (None, Some(Picker::Output)) => (OUTPUT_X, PICKER_W, Message::DevicePicker(None)),
        (None, None) => return None,
    };
    let panel = match (app.share_menu, app.device_picker) {
        (Some(page), _) => profile::menu(page, app.profile, app.view.screen_state == "active"),
        (None, Some(picker)) => device_panel(app, picker),
        (None, None) => return None,
    };
    // Rises 4 px into place while its content fades in, like the web .picker-panel.
    let shown = app.popover_at.map_or(1.0, |at| motion::progress(at, motion::POP));
    let (w, _) = app.size;
    let tools_x = OUTER + (w - 2.0 * OUTER - TOOLS) / 2.0;
    let x = (tools_x + group_x).clamp(OUTER, (w - width - OUTER).max(OUTER));
    let bottom = OUTER + DOCK_HEIGHT + 8.0 - 4.0 * (1.0 - shown);
    // A click outside or Esc closes it, like the web <details> pickers.
    let placed = panel.opacity(shown).pin(Some(x), None, None, Some(bottom)).modal_tx(true, move |app: &mut App, tx: &mut rune::Tx| crate::dispatch(app, close.clone(), tx));
    Some(placed)
}

/// .picker-panel: the label and the devices, the chosen one ticked.
fn device_panel(app: &App, picker: Picker) -> El {
    let view = &app.view;
    let (title, list, chosen): (&str, &[desktop_native::session::AudioDevice], &Option<String>) = match picker {
        Picker::Camera => ("Câmera", &view.cameras, &app.camera_device),
        Picker::Microphone => ("Microfone", &view.audio_inputs, &app.mic_device),
        Picker::Output => ("Saída de áudio", &view.audio_outputs, &app.output_device),
    };
    let mut rows = col().w_full().gap(2.0).child(el().px(8.0).py(6.0).child(strong(title, 14.0, theme::TEXT())));
    for room::Device(id, name) in room::devices(list) {
        let checked = &id == chosen;
        let pick = match picker {
            Picker::Camera => Message::CameraDevice(id),
            Picker::Microphone => Message::MicDevice(id),
            Picker::Output => Message::OutputDevice(id),
        };
        // The choice as a radio, its row lit.
        let radio = el().size(16.0, 16.0).radius(8.0).border(if checked { 5.0 } else { 1.5 }, if checked { theme::ACCENT() } else { theme::LINE_2() });
        let line = row().w_full().px(8.0).py(8.0).gap(10.0).center_y().radius(8.0).fill(if checked { theme::SURFACE_2() } else { rune::Color::TRANSPARENT }).hover_fill(theme::HOVER());
        rows = rows.child(theme::button(line.child(radio).child(label(name, 13.0, theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0)), Some(pick)));
    }
    // "Is my microphone working?": the level now, while it is on.
    if matches!(picker, Picker::Microphone) {
        let caption = if view.microphone_enabled { "Nível agora" } else { "Ligue o microfone para ver o nível" };
        let mut meter = col().w_full().px(8.0).pt(10.0).pb(6.0).gap(6.0).child(label(caption, 11.0, theme::FAINT()));
        if view.microphone_enabled {
            meter = meter.child(level_meter(view.local_level));
        }
        rows = rows.child(meter);
    }
    // The web's .sound-option, under the outputs, and #usage-metrics-option where the build reports.
    if matches!(picker, Picker::Output) {
        rows = rows.child(theme::toggle_row("Sons ao entrar, sair e compartilhar", 13.0, app.room_sounds, Message::ToggleRoomSounds));
        if crate::telemetry::enabled() {
            rows = rows.child(theme::toggle_row("Enviar estatísticas de uso anônimas", 13.0, app.metrics_on, Message::ToggleMetrics));
        }
    }
    theme::modal(col().w(PICKER_W).padding(8.0).child(rows))
}

/// 24 bars lit up to the level; `audioLevel` is linear, so its square root reads closer to loudness.
fn level_meter(level: f64) -> El {
    let lit = ((level.clamp(0.0, 1.0).sqrt() * 1.6).min(1.0) * 24.0).round() as usize;
    (0..24).fold(row().w_full().gap(2.0), |bars, i| bars.child(el().grow(1.0).w(0.0).h(10.0).radius(2.0).fill(if i < lit { theme::GREEN() } else { theme::LINE() })))
}

const PICKER_W: f32 = 280.0;
