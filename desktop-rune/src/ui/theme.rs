//! UI v4 tokens (client/src/jsMain/resources/ui.css), as desktop-native/src/ui/theme.rs has them
//! for iced, and the few looks shared by several screens.
use rune::shape::LineCap;
use rune::tok::{Family, TextStyle};
use rune::{Color, Cursor, El, Shape, Tx, col, el, row, text};

use crate::app::{App, Message};

pub const BARLOW: &[u8] = include_bytes!("../../../client/src/jsMain/resources/fonts/barlow-regular.ttf");
pub const BARLOW_BOLD: &[u8] = include_bytes!("../../../client/src/jsMain/resources/fonts/barlow-bold.ttf");
pub const SANS: Family = Family::Named("Barlow");
/// iced's Font::MONOSPACE on Windows.
pub const MONO: Family = Family::Named("Consolas");

fn hex(rgb: u32) -> Color {
    let c = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    // Rune keeps colours in linear light; the tokens are sRGB.
    Color { r: rune::color::srgb_decode(c(16)), g: rune::color::srgb_decode(c(8)), b: rune::color::srgb_decode(c(0)), a: 1.0 }
}

macro_rules! tokens {
    ($($name:ident = $rgb:literal),* $(,)?) => { $(#[allow(non_snake_case)] pub fn $name() -> Color { hex($rgb) })* };
}

tokens! {
    BG = 0x101318, SURFACE = 0x171d26, SURFACE_2 = 0x222b38, VIDEO = 0x13171e, LINE = 0x354151, LINE_2 = 0x4a586c,
    TEXT = 0xeef2fa, DIM = 0xaab6c8, FAINT = 0x8592a6, ACCENT = 0x8eb4fa, ON_ACCENT = 0x0c1022, RED = 0xef8791,
    RED_LINE = 0xa8525e, GREEN = 0x60c99b, HOVER = 0x2b3546, AMBER = 0xf2c46d, AMBER_LINE = 0x8a6d33,
    OWN_BUBBLE = 0x2649cc, ACCENT_HOVER = 0xa8c5fb, DANGER = 0x9b3845,
}

pub const RADIUS: f32 = 10.0;

/// Each person's own muted colour, the same everywhere: a hash of the name picks it.
pub fn hue(name: &str) -> Color {
    const HUES: [u32; 6] = [0x7a3b4f, 0x4a4a85, 0x2f5a73, 0x2f6b55, 0x7a5a2f, 0x5f3f7a];
    let sum = name.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    hex(HUES[sum % HUES.len()])
}

/// body { font: 14px Barlow }, iced's default size.
pub fn font(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0).family(SANS)
}

pub fn bold(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0).family(SANS)
}

pub fn mono(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).family(MONO)
}

/// Text at `size` in `color`.
pub fn label(content: impl Into<String>, size: f32, color: Color) -> El {
    text(content).font(font(size)).color(color)
}

pub fn strong(content: impl Into<String>, size: f32, color: Color) -> El {
    text(content).font(bold(size)).color(color)
}

/// The web's global `svg` rule: no fill, a 1.8 round stroke in currentColor. Each entry is one
/// path's data (the iced app's rects and circles written as paths).
pub fn icon(paths: &[&str], size: f32, color: Color) -> El {
    let shape = paths.iter().fold(Shape::new().view_box(24.0, 24.0), |shape, d| shape.stroke_svg(d, 1.8, LineCap::Round, color));
    el().size(size, size).shape(shape)
}

/// A filled glyph (the favourite star).
pub fn filled(d: &str, size: f32, color: Color) -> El {
    el().size(size, size).shape(Shape::new().view_box(24.0, 24.0).fill_svg(d, color).stroke_svg(d, 1.8, LineCap::Round, color))
}

/// The press handler that runs `message` through the app's update.
pub fn on(message: Message) -> impl Fn(&mut App, &mut Tx) + 'static {
    move |app: &mut App, tx: &mut Tx| crate::dispatch(app, message.clone(), tx)
}

/// A clickable box: pointer cursor, `press` on click; None leaves it inert and faded like :disabled.
pub fn button(content: El, press: Option<Message>) -> El {
    match press {
        Some(message) => content.cursor(Cursor::Pointer).on_press_tx(on(message)),
        None => content.opacity(0.5),
    }
}

/// .glass-chip, .strip-toggle and .chat-restore: a dark see-through square over the video.
pub fn glass_button(paths: &[&str], glyph: f32, size: f32, hint: &str, press: Message) -> El {
    let square = el().size(size, size).center().radius(8.0).fill(BG().alpha(0.92)).hover_fill(HOVER()).border(1.0, LINE_2()).child(icon(paths, glyph, TEXT()));
    button(square, Some(press)).help(hint).help_above()
}

/// .room-code and .chat-hide: surface-2 with a line border.
pub fn chip_button(content: El, press: Message) -> El {
    button(content.radius(7.0).fill(SURFACE_2()).hover_fill(HOVER()).border(1.0, LINE()), Some(press))
}

/// A row of a menu (.context-menu button, .picker-panel option): lit on hover.
pub fn menu_row(content: El, press: Message) -> El {
    button(row().w_full().padding(8.0).gap(8.0).center_y().radius(6.0).hover_fill(HOVER()).child(content.grow(1.0)), Some(press))
}

/// A menu row with a tick on the right when `checked`.
pub fn check_row(name: impl Into<String>, size: f32, checked: bool, press: Message) -> El {
    let tick = label(if checked { "✓" } else { "" }, 14.0, ACCENT());
    menu_row(row().gap(8.0).center_y().child(label(name, size, if checked { ACCENT() } else { TEXT() }).grow(1.0)).child(tick), press)
}

/// A setting switched on or off from a menu: the tick alone shows it, the text stays plain.
pub fn toggle_row(name: impl Into<String>, size: f32, on: bool, press: Message) -> El {
    let tick = label(if on { "✓" } else { "" }, 14.0, ACCENT());
    menu_row(row().gap(8.0).center_y().child(label(name, size, TEXT()).grow(1.0)).child(tick), press)
}

/// iced's built-in button::primary: accent, lighter on hover, 2 px corners.
pub fn primary(caption: &str, press: Option<Message>) -> El {
    button(el().px(16.0).py(8.0).radius(2.0).fill(ACCENT()).hover_fill(ACCENT_HOVER()).child(strong(caption, 14.0, ON_ACCENT())), press)
}

/// iced's built-in button::secondary, which the leave and feedback dialogs kept: grey, dark text,
/// lighter on hover. `pad` is iced's [vertical, horizontal] padding there.
pub fn grey(caption: &str, pad: [f32; 2], press: Message) -> El {
    let caption = label(caption, 14.0, hex(0x28292e));
    button(el().px(pad[1]).py(pad[0]).radius(2.0).fill(hex(0x7d828d)).hover_fill(hex(0x8f949f)).child(caption), Some(press))
}

/// .btn-secondary / .btn-ghost: text on a surface that lights on hover.
pub fn secondary(caption: &str, color: Color, press: Message) -> El {
    button(el().px(12.0).py(8.0).radius(8.0).hover_fill(HOVER()).child(label(caption, 14.0, color)), Some(press))
}

/// .btn-error
pub fn danger(caption: &str, press: Message) -> El {
    button(el().px(16.0).py(8.0).radius(2.0).fill(DANGER()).hover_fill(RED_LINE()).child(strong(caption, 14.0, Color::WHITE)), Some(press))
}

/// .switch: a 34×20 track with a 14 px knob, accent when on.
pub fn switch(on: bool) -> El {
    let knob = el().size(14.0, 14.0).radius(7.0).fill(TEXT());
    let track = row().size(34.0, 20.0).padding(3.0).radius(10.0).fill(if on { ACCENT() } else { LINE() });
    if on { track.justify_end().child(knob) } else { track.child(knob) }
}

/// A 1 px line in the border colour, for the web's border-top and border-bottom.
pub fn rule() -> El {
    el().w_full().h(1.0).fill(LINE())
}

/// .modal-panel
pub fn modal(content: El) -> El {
    content.fill(SURFACE()).radius(13.0).border(1.0, LINE_2())
}

/// A dialog: an icon in its colour, a short title, the why, and buttons named after what they do.
pub fn dialog(paths: &[&str], color: Color, title: &str, body: &str, actions: El) -> El {
    col()
        .w(420.0)
        .padding(24.0)
        .gap(12.0)
        .radius(16.0)
        .fill(SURFACE())
        .border(1.0, LINE_2())
        .shadow(10.0, 30.0, Color::BLACK.alpha(0.45))
        .child(el().size(44.0, 44.0).center().radius(22.0).fill(color.alpha(0.15)).child(icon(paths, 22.0, color)))
        .child(strong(title, 18.0, TEXT()))
        .child(label(body, 14.0, DIM()).wrap().shrink())
        .child(row().w_full().pt(8.0).gap(8.0).justify_end().child(actions))
}

/// .modal-backdrop: 68% black over the window, `shown` 0 to 1 while it fades in; nothing behind
/// it takes clicks or keys.
pub fn backdrop(shown: f32) -> El {
    col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::BLACK.alpha(0.68 * shown)).modal_trap()
}

/// A slider like iced's: 0..=100, a 4 px rail with the accent part filled and a 14 px knob.
pub fn slider(value: u8, width: Option<f32>, set: impl Fn(&mut App, u8, &mut Tx) + 'static) -> El {
    let t = f32::from(value) / 100.0;
    let rail = row().w_full().h(4.0).radius(2.0).fill(LINE()).child(el().w_frac(t).h_full().radius(2.0).fill(ACCENT()));
    // The knob's left edge at t of the width it can travel (the whole width but its own 14 px).
    let knob = row().w_full().h(14.0).child(el().w_frac(t)).child(el().size(14.0, 14.0).radius(7.0).fill(ACCENT()));
    let base = match width {
        Some(w) => el().w(w),
        None => el().w_full(),
    };
    base.h(18.0)
        .cursor(Cursor::Pointer)
        .child(el().pin(Some(7.0), Some(7.0), Some(7.0), None).child(rail))
        .child(el().pin(Some(0.0), Some(2.0), Some(14.0), None).child(knob))
        .on_drag(move |app: &mut App, drag: &mut rune::Drag, tx: &mut Tx| {
            let value = ((drag.x - 7.0) / (drag.w - 14.0).max(1.0)).clamp(0.0, 1.0);
            set(app, (value * 100.0).round() as u8, tx);
        })
}
