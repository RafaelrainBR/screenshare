//! Prototype of the desktop UI in Rune: the join screen and the room's chat column, drawn with the
//! app's own colours and embedded Barlow, to judge Rune's text against iced's before migrating.
//! A bar at the top switches Rune's text rasterisers live (`FontSmoothing`).
#![windows_subsystem = "windows"]

use rune::shape::LineCap;
use rune::tok::{Family, TextStyle};
use rune::{App, AppSpec, Color, Cursor, Cx, El, FontSmoothing, Shape, TextEdit, Tx, col, el, row, text, text_input};

const FONTS: [&[u8]; 5] = [
    include_bytes!("../../client/src/jsMain/resources/fonts/barlow-regular.ttf"),
    include_bytes!("../../client/src/jsMain/resources/fonts/barlow-semibold.ttf"),
    include_bytes!("../../client/src/jsMain/resources/fonts/barlow-bold.ttf"),
    include_bytes!("../../client/src/jsMain/resources/fonts/jetbrainsmono-regular.ttf"),
    include_bytes!("../../client/src/jsMain/resources/fonts/jetbrainsmono-bold.ttf"),
];
const LOGO: &[u8] = include_bytes!("../../client/src/jsMain/resources/brand/screenshare-logo-on-dark.svg");

const BARLOW: Family = Family::Named("Barlow");
const MONO: Family = Family::Named("JetBrains Mono");

fn style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).family(BARLOW)
}

/// The iced theme's colours (desktop-native/src/ui/theme.rs).
struct Palette {
    bg: Color,
    surface: Color,
    surface_2: Color,
    video: Color,
    line: Color,
    text: Color,
    dim: Color,
    faint: Color,
    accent: Color,
    on_accent: Color,
    red: Color,
}

fn palette() -> Palette {
    let c = |h: &str| rune::color::hex(h).expect("colour");
    Palette {
        bg: c("#101318"),
        surface: c("#171d26"),
        surface_2: c("#222b38"),
        video: c("#13171e"),
        line: c("#354151"),
        text: c("#eef2fa"),
        dim: c("#aab6c8"),
        faint: c("#8592a6"),
        accent: c("#8eb4fa"),
        on_accent: c("#0c1022"),
        red: c("#ef8791"),
    }
}

const PERSON: &str = "M16 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0M4 21a8 8 0 0 1 16 0";
const HASH: &str = "M5 9h15M4 15h15M10 3 8 21M16 3l-2 18";
const ARROW: &str = "M5 12h14M13 6l6 6-6 6";
const SEND: &str = "M22 2 11 13M22 2l-7 20-4-9-9-4z";
const MIC_OFF: &str = "M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0V5M5 11a7 7 0 0 0 14 0M12 18v3M8 21h8M3 3l18 18";

fn icon(d: &str, size: f32, color: Color) -> El {
    el().size(size, size).shape(Shape::new().view_box(24.0, 24.0).stroke_svg(d, 1.8, LineCap::Round, color))
}

#[derive(PartialEq)]
enum Screen {
    Join,
    Room,
}

struct State {
    screen: Screen,
    name: TextEdit,
    room: TextEdit,
    draft: TextEdit,
    autostart: bool,
    messages: Vec<(&'static str, String, &'static str)>,
    smoothing: FontSmoothing,
    logo: rune::Pixels,
}

fn logo() -> rune::Pixels {
    let pixels = rune::Pixels::new();
    let tree = resvg::usvg::Tree::from_data(LOGO, &resvg::usvg::Options::default()).expect("logo");
    // Twice the drawn size, so it stays sharp at 200%.
    let (w, h) = (224u32, 174u32);
    let mut map = resvg::tiny_skia::Pixmap::new(w, h).expect("pixmap");
    let size = tree.size();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut map.as_mut());
    // tiny-skia is premultiplied; Pixels wants straight RGBA.
    let rgba = map.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    pixels.set(w, h, rgba);
    pixels
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let p = palette();
    let body = match s.screen {
        Screen::Join => join(s, &p),
        Screen::Room => room(s, &p),
    };
    col().w_full().h_full().fill(p.bg).child(modes(s, &p)).child(body.grow(1.0).min_h(0.0))
}

/// Not part of the app: the rasteriser switch for comparing.
fn modes(s: &State, p: &Palette) -> El {
    let mut bar = row().w_full().px(12.0).py(6.0).gap(4.0).center_y().fill(p.surface).border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .child(text("Texto:").font(style(12.0, 400.0)).color(p.faint));
    for mode in FontSmoothing::ALL {
        let on = mode == s.smoothing;
        bar = bar.child(
            el().key(format!("mode-{mode:?}")).px(8.0).py(3.0).radius(6.0).cursor(Cursor::Pointer)
                .fill(if on { p.accent } else { Color::TRANSPARENT }).hover_fill(if on { p.accent } else { p.surface_2 })
                .child(text(format!("{mode:?}")).font(style(12.0, 600.0)).color(if on { p.on_accent } else { p.dim }))
                .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                    s.smoothing = mode;
                    tx.set_font_smoothing(mode);
                }),
        );
    }
    bar
}

fn field<'a>(edit: &TextEdit, key: &str, placeholder: &str, glyph: &str, p: &Palette, bind: fn(&mut State) -> &mut TextEdit) -> El {
    let input = text_input(edit, style(14.0, 400.0)).key(key).single_line().placeholder(placeholder, p.faint).color(p.text)
        .grow(1.0).on_edit(bind);
    row().w_full().h(44.0).px(12.0).gap(10.0).center_y().radius(8.0).fill(p.bg).border(1.0, p.line)
        .child(icon(glyph, 18.0, p.dim)).child(input)
}

fn join(s: &State, p: &Palette) -> El {
    let label = |t: &str| text(t).font(style(14.0, 400.0)).color(p.text);
    let check = row().gap(9.0).center_y().cursor(Cursor::Pointer)
        .child(el().size(16.0, 16.0).radius(4.0).border(1.0, p.line).fill(if s.autostart { p.accent } else { p.bg }))
        .child(text("Iniciar com o sistema e voltar a esta sala").font(style(13.0, 400.0)).color(p.text))
        .on_press(|s: &mut State| s.autostart = !s.autostart);
    let enter = row().key("join").w_full().h(42.0).center().gap(6.0).radius(8.0).fill(p.accent).cursor(Cursor::Pointer)
        .child(text("Entrar na sala").font(style(14.0, 600.0)).color(p.on_accent))
        .child(icon(ARROW, 18.0, p.on_accent))
        .on_press(|s: &mut State| s.screen = Screen::Room);
    let private = el().w_full().h(38.0).center().radius(8.0).hover_fill(p.line).cursor(Cursor::Pointer)
        .child(text("Criar sala privada").font(style(14.0, 400.0)).color(p.dim));
    let fields = col().w_full().gap(8.0)
        .child(label("Seu nome"))
        .child(field(&s.name, "name", "Como você aparece na sala", PERSON, p, |s| &mut s.name))
        .child(label("Código da sala"))
        .child(field(&s.room, "room", "ex: 4f8a2c1e", HASH, p, |s| &mut s.room))
        .child(text("Código opcional ao criar uma sala.").font(style(11.0, 400.0)).color(p.faint))
        .child(check)
        .child(el().h(5.0))
        .child(enter)
        .child(private);
    let card = col().w(430.0).padding(28.0).gap(22.0).radius(14.0).fill(p.surface).border(1.0, p.line)
        .child(el().size(112.0, 87.0).pixels(&s.logo))
        .child(col().gap(7.0)
            .child(text("Participar de uma sala").font(style(26.0, 700.0)).color(p.text))
            .child(text("Use um código recebido ou deixe vazio para criar uma sala.").font(style(14.0, 400.0)).color(p.dim)))
        .child(fields);
    col().w_full().center().padding(24.0).child(card)
}

fn room(s: &State, p: &Palette) -> El {
    let stage = col().grow(1.0).h_full().padding(12.0).gap(10.0)
        .child(col().w_full().grow(1.0).center().gap(4.0).radius(10.0).fill(p.video).border(1.0, p.line)
            .child(text("Nenhuma tela compartilhada").font(style(14.0, 700.0)).color(p.text))
            .child(text("Compartilhe sua tela ou aguarde outra pessoa.").font(style(14.0, 400.0)).color(p.dim)))
        .child(row().w_full().center().child(
            el().key("leave").px(14.0).py(8.0).radius(8.0).border(1.0, p.line).cursor(Cursor::Pointer).hover_fill(p.surface_2)
                .child(text("Sair da sala").font(style(13.0, 600.0)).color(p.red))
                .on_press(|s: &mut State| s.screen = Screen::Join),
        ));
    let name = s.name.text.trim();
    let me = if name.is_empty() { "Ana" } else { name };
    let header = row().w_full().h(44.0).px(8.0).gap(8.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .child(text("Conversa").font(style(15.0, 700.0)).color(p.text).grow(1.0))
        .child(row().px(8.0).py(4.0).gap(6.0).center_y().radius(6.0).fill(p.surface_2).border(1.0, p.line)
            .child(text("SALA").font(TextStyle::new(11.0, 400.0).family(MONO)).color(p.faint))
            .child(text("festa-do-cs").font(TextStyle::new(13.0, 700.0).family(MONO)).color(p.text)));
    let person = |initial: &str, who: String, muted: bool| {
        let mut line = row().w_full().gap(8.0).center_y().py(3.0)
            .child(el().size(22.0, 22.0).radius(11.0).fill(p.surface_2).center().child(text(initial.to_owned()).font(style(11.0, 700.0)).color(p.text)))
            .child(text(who).font(style(14.0, 400.0)).color(p.text).grow(1.0));
        if muted {
            line = line.child(icon(MIC_OFF, 16.0, p.red));
        }
        line
    };
    let people = col().w_full().px(8.0).py(8.0).gap(2.0).border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .child(text("Na sala · 2").font(style(12.0, 400.0)).color(p.dim))
        .child(person("A", format!("{me} (Você)"), true))
        .child(person("B", "Bruno".to_owned(), false));
    let mut messages = col().w_full().grow(1.0).min_h(0.0).px(8.0).py(10.0).gap(12.0);
    for (who, body, at) in &s.messages {
        let mine = *who == "Você";
        let bubble = el().px(10.0).py(7.0).radius(8.0).fill(if mine { p.accent } else { p.surface_2 }).max_w(220.0)
            .child(text(body.clone()).font(style(14.0, 400.0)).color(if mine { p.on_accent } else { p.text }).wrap().shrink()).shrink();
        messages = messages.child(
            row().w_full().gap(8.0)
                .child(el().size(26.0, 26.0).radius(13.0).fill(p.surface_2).center().child(text(who[..1].to_owned()).font(style(11.0, 700.0)).color(p.text)))
                .child(col().gap(4.0).shrink()
                    .child(row().gap(6.0).center_y()
                        .child(text(*who).font(style(12.0, 400.0)).color(p.dim))
                        .child(text(*at).font(TextStyle::new(11.0, 400.0).family(MONO)).color(p.faint)))
                    .child(bubble)),
        );
    }
    let composer = row().w_full().padding(8.0).gap(6.0).border_sides([1.0, 0.0, 0.0, 0.0], p.line)
        .child(row().grow(1.0).h(38.0).px(10.0).center_y().radius(8.0).fill(p.bg).border(1.0, p.line)
            .child(text_input(&s.draft, style(14.0, 400.0)).key("draft").single_line().placeholder("Mensagem", p.faint).color(p.text).grow(1.0)
                .on_edit(|s: &mut State| &mut s.draft).on_submit(|s: &mut State, _| send(s))))
        .child(el().size(38.0, 38.0).center().radius(8.0).fill(p.accent).cursor(Cursor::Pointer).child(icon(SEND, 16.0, p.on_accent)).on_press(send));
    let chat = col().w(300.0).h_full().min_h(0.0).fill(p.surface).border_sides([0.0, 0.0, 0.0, 1.0], p.line)
        .child(header).child(people).child(messages).child(composer);
    row().w_full().h_full().min_h(0.0).child(stage).child(chat)
}

fn send(s: &mut State) {
    let body = s.draft.text.trim().to_owned();
    if !body.is_empty() {
        s.messages.push(("Você", body, "21:49"));
        s.draft.clear();
    }
}

fn main() {
    for (i, bytes) in FONTS.into_iter().enumerate() {
        if i == 1 && std::env::var_os("SS_NO_SEMIBOLD").is_some() { continue; }
        rune::text::add_font(bytes);
    }
    let spec = AppSpec { scenes: &[("room", |s: &mut State| s.screen = Screen::Room)], ..AppSpec::new("Screenshare (Rune)", (1280.0, 780.0), initial, view) };
    App::new(spec).font_smoothing(smoothing()).run();
}

/// DirectWrite (Chromium's text) on Windows; `SS_TEXT=<mode>` picks another for headless comparisons.
fn smoothing() -> FontSmoothing {
    let chosen = std::env::var("SS_TEXT").ok().and_then(|name| FontSmoothing::ALL.into_iter().find(|mode| format!("{mode:?}") == name));
    chosen.unwrap_or(if cfg!(windows) { FontSmoothing::DirectWrite } else { FontSmoothing::WindfoilChromium })
}

fn initial() -> State {
    State {
        screen: Screen::Join,
        name: TextEdit::new("Ana"),
        room: TextEdit::new(""),
        draft: TextEdit::new(""),
        autostart: false,
        messages: vec![
            ("Sistema", "Você entrou na sala festa-do-cs".to_owned(), "21:47"),
            ("Bruno", "cheguei, já tô no Discord".to_owned(), "21:48"),
            ("Você", "Bora? Vou compartilhar o jogo agora".to_owned(), "21:48"),
        ],
        smoothing: smoothing(),
        logo: logo(),
    }
}
