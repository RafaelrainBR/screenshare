//! Visual proposals inspired by kall (github.com/devwckd/kall, MIT), drawn as `--scene p-*` mockups
//! over the sample data. Branch claude/rune-proposals only: nothing here ships. An approved
//! proposal is rebuilt properly in the real view.
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use rune::{Color, El, col, el, row, text};

use crate::app::{self, App};
use crate::ui::theme::{self, label, strong};
use crate::ui::{icons, room};

mod r2;

static CURRENT: Mutex<Option<&'static str>> = Mutex::new(None);

/// Picks the mockup (None draws the real screen) and the palette: 0 current, 1 neutral, 2 light.
fn pick(name: Option<&'static str>, palette: usize) {
    *CURRENT.lock().unwrap() = name;
    theme::PALETTE.store(palette, Ordering::Relaxed);
}

pub const SCENES: &[(&str, fn(&mut App))] = &[
    ("p-sala-a", |app| {
        app::sample_video(app);
        pick(Some("sala-a"), 0);
    }),
    ("p-sala-b", |app| {
        app::sample_video(app);
        pick(Some("sala-b"), 0);
    }),
    ("p-sala-c", |app| {
        app::sample_video(app);
        pick(Some("sala-c"), 0);
    }),
    ("p-dock-a", |app| {
        app::sample_room(app);
        pick(Some("dock-a"), 0);
    }),
    ("p-dock-b", |app| {
        app::sample_room(app);
        pick(Some("dock-b"), 0);
    }),
    ("p-dock-c", |app| {
        app::sample_room(app);
        pick(Some("dock-c"), 0);
    }),
    ("p-pessoas-a", |app| {
        app::sample_room(app);
        pick(Some("pessoas-a"), 0);
    }),
    ("p-pessoas-b", |app| {
        app::sample_room(app);
        pick(Some("pessoas-b"), 0);
    }),
    ("p-menu-a", |app| {
        app::sample_video(app);
        pick(Some("menu-a"), 0);
    }),
    ("p-menu-b", |app| {
        app::sample_video(app);
        pick(Some("menu-b"), 0);
    }),
    ("p-menu-c", |app| {
        app::sample_video(app);
        pick(Some("menu-c"), 0);
    }),
    ("p-aviso-a", |app| {
        app::sample_video(app);
        pick(Some("aviso-a"), 0);
    }),
    ("p-aviso-b", |app| {
        app::sample_video(app);
        pick(Some("aviso-b"), 0);
    }),
    ("p-dialogo-a", |app| {
        app::sample_video(app);
        pick(Some("dialogo-a"), 0);
    }),
    ("p-dialogo-b", |app| {
        app::sample_video(app);
        pick(Some("dialogo-b"), 0);
    }),
    ("p-dialogo-c", |app| {
        app::sample_video(app);
        pick(Some("dialogo-c"), 0);
    }),
    ("p-entrada-a", |_| pick(Some("entrada-a"), 0)),
    ("p-entrada-b", |_| pick(Some("entrada-b"), 0)),
    ("p-entrada-c", |_| pick(Some("entrada-c"), 0)),
    ("p-assistente-a", |app| {
        app::sample_room(app);
        pick(Some("assistente-a"), 0);
    }),
    ("p-assistente-b", |app| {
        app::sample_room(app);
        pick(Some("assistente-b"), 0);
    }),
    ("p-painel-a", |app| {
        app::sample_room(app);
        pick(Some("painel-a"), 0);
    }),
    ("p-painel-b", |app| {
        app::sample_room(app);
        pick(Some("painel-b"), 0);
    }),
    // Round 2 (02/12): the current palette only.
    ("r2-sala-a1", |app| {
        app::sample_video(app);
        pick(Some("r2-sala-a1"), 0);
    }),
    ("r3-sala-a2-hoje", |app| {
        app::sample_video(app);
        pick(Some("r3-sala-a2-hoje"), 0);
    }),
    ("r3-sala-a2-cor", |app| {
        app::sample_video(app);
        pick(Some("r3-sala-a2-cor"), 0);
    }),
    ("r2-sala-a2", |app| {
        app::sample_video(app);
        pick(Some("r2-sala-a2"), 0);
    }),
    ("r2-sala-c1", |app| {
        app::sample_video(app);
        pick(Some("r2-sala-c1"), 0);
    }),
    ("r2-sala-c2", |app| {
        app::sample_video(app);
        pick(Some("r2-sala-c2"), 0);
    }),
    ("r2-sala-c3", |app| {
        app::sample_video(app);
        pick(Some("r2-sala-c3"), 0);
    }),
    ("r2-dock-a1", |_| pick(Some("r2-dock-a1"), 0)),
    ("r2-dock-a2", |_| pick(Some("r2-dock-a2"), 0)),
    ("r2-entrada-c1", |_| pick(Some("r2-entrada-c1"), 0)),
    ("r2-entrada-c2", |_| pick(Some("r2-entrada-c2"), 0)),
    ("r2-entrada-c3", |app| {
        app.rooms.clear();
        pick(Some("r2-entrada-c3"), 0);
    }),
    ("r2-painel-b1", |app| {
        app::sample_room(app);
        pick(Some("r2-painel-b1"), 0);
    }),
    ("r2-painel-b2", |app| {
        app::sample_room(app);
        pick(Some("r2-painel-b2"), 0);
    }),
    ("r2-sair-1", |app| {
        app::sample_video(app);
        pick(Some("r2-sair-1"), 0);
    }),
    ("r2-sair-2", |app| {
        app::sample_video(app);
        pick(Some("r2-sair-2"), 0);
    }),
];

/// The mockup the scene picked, if any.
pub fn view(app: &App, logo: &rune::Pixels) -> Option<El> {
    let name = (*CURRENT.lock().unwrap())?;
    Some(match name {
        "sala-a" => sala_a(app),
        "sala-b" => sala_b(app),
        "sala-c" => sala_c(app),
        "dock-a" | "dock-b" | "dock-c" => dock_showcase(name),
        "pessoas-a" => pessoas_a(app),
        "pessoas-b" => pessoas_b(app),
        "menu-a" => over_stage(app, peer_menu(app)),
        "menu-b" => over_stage(app, share_menu()),
        "menu-c" => over_stage(app, device_menu()),
        "aviso-a" => aviso_a(app),
        "aviso-b" => aviso_b(app),
        "dialogo-a" => dialogo_a(app),
        "dialogo-b" => dialogo_b(app),
        "dialogo-c" => dialogo_c(app),
        "entrada-a" => entrada_a(app, logo),
        "entrada-b" => entrada_b(app, logo),
        "entrada-c" => entrada_c(app, logo),
        "assistente-a" => assistente_a(app),
        "assistente-b" => assistente_b(app),
        "painel-a" => painel_a(app),
        "painel-b" => painel_b(app),
        "r2-sala-a1" => r2::sala_a1(app),
        "r2-sala-a2" => r2::sala_a2(app),
        "r3-sala-a2-hoje" => r2::sala_a2_list(app, false),
        "r3-sala-a2-cor" => r2::sala_a2_list(app, true),
        "r2-sala-c1" => r2::sala_c(app, r2::Focus::Moving),
        "r2-sala-c2" => r2::sala_c(app, r2::Focus::Resting),
        "r2-sala-c3" => r2::sala_c(app, r2::Focus::Chat),
        "r2-dock-a1" => r2::dock_states(),
        "r2-dock-a2" => r2::dock_menu_and_compact(),
        "r2-entrada-c1" => r2::entrada_c1(app, logo),
        "r2-entrada-c2" => r2::entrada_c2(app, logo),
        "r2-entrada-c3" => r2::entrada_c3(app, logo),
        "r2-painel-b1" => r2::painel_b(app, false),
        "r2-painel-b2" => r2::painel_b(app, true),
        "r2-sair-1" => r2::sair(app, false),
        "r2-sair-2" => r2::sair(app, true),
        _ => return None,
    })
}

// ---------- shared pieces ----------

/// kall gives each person a muted colour of their own; the hash keeps it stable.
fn hue(name: &str) -> Color {
    const HUES: [u32; 6] = [0x7a3b4f, 0x4a4a85, 0x2f5a73, 0x2f6b55, 0x7a5a2f, 0x5f3f7a];
    let sum = name.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    let rgb = HUES[sum % HUES.len()];
    let c = |shift: u32| rune::color::srgb_decode(((rgb >> shift) & 0xff) as f32 / 255.0);
    Color { r: c(16), g: c(8), b: c(0), a: 1.0 }
}

fn avatar(name: &str, size: f32, speaking: bool) -> El {
    let circle = el().size(size, size).center().radius(size / 2.0).fill(hue(name)).child(strong(room::initials(name), size * 0.38, Color::WHITE));
    if speaking { circle.border(2.0, theme::GREEN()) } else { circle }
}

fn people(app: &App) -> Vec<(&str, bool, bool, bool)> {
    // (name, me, muted, speaking)
    app.view.participants.iter().map(|p| (p.username.as_str(), app.view.local_socket_id.as_deref() == Some(p.socket_id.as_str()), p.is_muted, app.view.speaking.contains(&p.socket_id))).collect()
}

/// A dark chip over a video or a card: kall's name label.
fn name_chip(name: &str, muted: bool) -> El {
    let mut chip = row().px(9.0).py(5.0).gap(6.0).center_y().radius(7.0).fill(Color::BLACK.alpha(0.55));
    if muted {
        chip = chip.child(theme::icon(icons::MIC_OFF, 14.0, theme::RED()));
    }
    chip.child(label(name, 13.0, Color::WHITE).nowrap())
}

fn video(app: &App) -> El {
    room::video_content(app, &("b".to_owned(), false), String::new())
}

fn screen_tile(app: &App, radius: f32) -> El {
    let controls = row().gap(6.0).child(glass(icons::FULLSCREEN)).child(glass(icons::FLOAT)).child(glass(icons::DOTS));
    el().w_full()
        .h_full()
        .radius(radius)
        .fill(theme::VIDEO())
        .clip_rounded(radius)
        .child(video(app))
        .child(name_chip("Bruno Lima · tela", false).pin(Some(12.0), None, None, Some(12.0)))
        .child(controls.pin(None, Some(12.0), Some(12.0), None))
}

fn glass(paths: &[&str]) -> El {
    el().size(34.0, 34.0).center().radius(17.0).fill(Color::BLACK.alpha(0.5)).child(theme::icon(paths, 17.0, Color::WHITE))
}

fn chip(content: impl Into<String>, color: Color) -> El {
    el().px(9.0).py(3.0).radius(10.0).fill(color.alpha(0.14)).child(label(content, 12.0, color).nowrap())
}

fn dot(color: Color) -> El {
    el().size(8.0, 8.0).radius(4.0).fill(color)
}

fn primary(caption: &str) -> El {
    el().px(18.0).py(10.0).center().radius(10.0).fill(theme::ACCENT()).child(strong(caption, 14.0, theme::ON_ACCENT()))
}

fn ghost(caption: &str) -> El {
    el().px(16.0).py(10.0).center().radius(10.0).fill(theme::SURFACE_2()).child(label(caption, 14.0, theme::TEXT()))
}

fn danger(caption: &str) -> El {
    el().px(18.0).py(10.0).center().radius(10.0).fill(theme::DANGER()).child(strong(caption, 14.0, Color::WHITE))
}

/// The chat column without the people list and the room chip (they moved to the header).
fn chat_column(app: &App, width: f32) -> El {
    let head = row().w_full().h(48.0).px(14.0).center_y().child(strong("Conversa", 14.0, theme::TEXT()).grow(1.0)).child(theme::icon(icons::CHEVRON_RIGHT, 16.0, theme::DIM()));
    chat_column_head(app, width, head)
}

fn chat_column_head(app: &App, width: f32, head: El) -> El {
    let mut messages = col().w_full().px(14.0).py(14.0).gap(14.0);
    for m in &app.view.messages {
        let own = m.sender_socket_id.as_deref() == app.view.local_socket_id.as_deref();
        let who = row().gap(8.0).center_y().child(strong(if own { "Você" } else { m.username.as_str() }, 13.0, theme::TEXT())).child(label("21:0".to_owned() + if own { "1" } else { "0" }, 11.0, theme::FAINT()));
        let body = col().gap(3.0).grow(1.0).w(0.0).child(who).child(label(m.content.as_str(), 14.0, theme::TEXT()).wrap().shrink());
        messages = messages.child(row().w_full().gap(10.0).items_start().child(avatar(&m.username, 30.0, false)).child(body));
    }
    let composer = row().w_full().h(40.0).px(12.0).center_y().radius(10.0).fill(theme::SURFACE_2()).child(label("Mensagem para a sala", 13.0, theme::FAINT()).grow(1.0)).child(theme::icon(icons::ARROW, 16.0, theme::DIM()));
    col()
        .w(width)
        .h_full()
        .fill(theme::SURFACE())
        .child(head)
        .child(theme::rule())
        .child(col().w_full().grow(1.0).min_h(0.0).child(messages))
        .child(el().w_full().padding(12.0).child(composer))
}

fn vline(h: f32) -> El {
    el().w(1.0).h(h).fill(theme::LINE())
}

/// The room's top bar of proposal sala-a: code, who is in, copy.
fn header(app: &App) -> El {
    let faces = people(app).into_iter().fold(row().gap(-6.0), |r, (name, _, _, speaking)| r.child(avatar(name, 26.0, speaking).border(2.0, theme::BG())));
    row()
        .w_full()
        .h(56.0)
        .px(18.0)
        .gap(12.0)
        .center_y()
        .child(theme::icon(icons::SCREEN, 20.0, theme::ACCENT()))
        .child(text("festa-do-cs").font(theme::mono(16.0, 600.0)).color(theme::TEXT()))
        .child(chip("3 na sala", theme::GREEN()))
        .child(el().grow(1.0))
        .child(faces)
        .child(row().px(12.0).py(7.0).gap(7.0).center_y().radius(9.0).fill(theme::SURFACE_2()).child(theme::icon(icons::COPY, 15.0, theme::TEXT())).child(label("Copiar link", 13.0, theme::TEXT())))
}

// ---------- docks ----------

#[derive(Clone, Copy)]
struct DockState {
    sharing: bool,
    camera: bool,
    mic: bool,
    output: bool,
}

const RESTING: DockState = DockState { sharing: false, camera: false, mic: false, output: true };
const LIVE: DockState = DockState { sharing: true, camera: true, mic: true, output: true };

fn glyphs(s: DockState) -> [(&'static [&'static str], bool, &'static str); 4] {
    [
        (if s.sharing { icons::STOP_SCREEN } else { icons::SCREEN }, false, if s.sharing { "Parar" } else { "Tela" }),
        (if s.camera { icons::CAMERA_ON } else { icons::CAMERA_OFF }, !s.camera, "Câmera"),
        (if s.mic { icons::MIC } else { icons::MIC_OFF }, !s.mic, "Microfone"),
        (if s.output { icons::OUTPUT } else { icons::OUTPUT_OFF }, !s.output, "Som"),
    ]
}

/// A: a floating pill of round buttons; each tool and its chevron share one rounded group, and leave
/// is the red circle with our arrow.
fn dock_a(s: DockState) -> El {
    let mut pill = row().padding(8.0).gap(8.0).center_y().radius(32.0).fill(theme::SURFACE()).border(1.0, theme::LINE()).shadow(8.0, 24.0, Color::BLACK.alpha(0.35));
    for (i, (paths, off, _)) in glyphs(s).into_iter().enumerate() {
        let (fill, glyph) = if off { (theme::RED().alpha(0.14), theme::RED()) } else if i == 0 && s.sharing { (theme::GREEN().alpha(0.16), theme::GREEN()) } else { (theme::SURFACE_2(), theme::TEXT()) };
        let group = row()
            .h(48.0)
            .center_y()
            .radius(24.0)
            .fill(fill)
            .child(el().size(48.0, 48.0).center().child(theme::icon(paths, 21.0, glyph)))
            .child(el().w(22.0).h(48.0).pr(6.0).center().child(theme::icon(icons::CHEVRON_DOWN, 12.0, glyph.alpha(0.8))));
        pill = pill.child(group);
        if i == 0 {
            pill = pill.child(vline(26.0));
        }
    }
    pill.child(vline(26.0)).child(el().size(48.0, 48.0).center().radius(24.0).fill(theme::DANGER()).child(theme::icon(icons::LEAVE, 21.0, Color::WHITE)))
}

/// B: big buttons with a caption under each; the caption half opens the picker.
fn dock_b(s: DockState) -> El {
    let mut bar = row().gap(6.0).center_y();
    for (i, (paths, off, caption)) in glyphs(s).into_iter().enumerate() {
        let glyph = if off { theme::RED() } else if i == 0 && s.sharing { theme::GREEN() } else { theme::TEXT() };
        let fill = if off { theme::RED().alpha(0.12) } else { theme::SURFACE_2() };
        let button = col()
            .w(84.0)
            .h(58.0)
            .center()
            .gap(4.0)
            .radius(12.0)
            .fill(fill)
            .child(theme::icon(paths, 20.0, glyph))
            .child(row().gap(3.0).center_y().child(label(caption, 11.0, if off { theme::RED() } else { theme::DIM() })).child(theme::icon(icons::CHEVRON_DOWN, 10.0, theme::FAINT())));
        bar = bar.child(button);
        if i == 0 {
            bar = bar.child(el().w(10.0));
        }
    }
    let leave = col().w(84.0).h(58.0).center().gap(4.0).radius(12.0).border(1.0, theme::RED_LINE()).child(theme::icon(icons::LEAVE, 20.0, theme::RED())).child(label("Sair", 11.0, theme::RED()));
    row().w_full().px(16.0).center_y().child(el().grow(1.0)).child(bar).child(el().grow(1.0)).child(leave)
}

/// C: status on the left, the tools in one segmented bar, a labelled leave on the right.
fn dock_c(s: DockState) -> El {
    let status = row().gap(8.0).center_y().child(dot(theme::GREEN())).child(col().gap(1.0).child(strong("Conectado", 13.0, theme::TEXT())).child(label("festa-do-cs · 32 ms", 11.0, theme::FAINT())));
    let mut tools = row().h(44.0).center_y().radius(12.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE());
    for (i, (paths, off, _)) in glyphs(s).into_iter().enumerate() {
        let glyph = if off { theme::RED() } else if i == 0 && s.sharing { theme::GREEN() } else { theme::TEXT() };
        if i > 0 {
            tools = tools.child(vline(22.0));
        }
        tools = tools.child(row().h(44.0).px(12.0).gap(6.0).center_y().child(theme::icon(paths, 19.0, glyph)).child(theme::icon(icons::CHEVRON_DOWN, 11.0, theme::FAINT())));
    }
    let leave = row().px(14.0).py(10.0).gap(8.0).center_y().radius(10.0).border(1.0, theme::RED_LINE()).child(theme::icon(icons::LEAVE, 17.0, theme::RED())).child(label("Sair da sala", 13.0, theme::RED()));
    row().w_full().px(16.0).center_y().child(el().w(220.0).child(status)).child(el().grow(1.0)).child(tools).child(el().grow(1.0)).child(el().w(220.0).child(row().w_full().justify_end().child(leave)))
}

fn dock_showcase(name: &str) -> El {
    let build: fn(DockState) -> El = match name {
        "dock-a" => dock_a,
        "dock-b" => dock_b,
        _ => dock_c,
    };
    let case = |title: &str, s: DockState| {
        let stage = el().w_full().h(150.0).radius(12.0).fill(theme::VIDEO()).border(1.0, theme::LINE());
        let docked = if name == "dock-a" { stage.child(row().w_full().justify_center().pin(Some(0.0), None, Some(0.0), Some(14.0)).child(build(s))) } else { col().w_full().gap(0.0).child(stage).child(el().w_full().h(74.0).center_y().child(build(s))) };
        col().w_full().gap(8.0).child(label(title, 13.0, theme::DIM())).child(docked)
    };
    col().w_full().h_full().padding(24.0).gap(22.0).fill(theme::BG()).child(case("Em repouso: câmera e microfone desligados", RESTING)).child(case("Compartilhando, com câmera e microfone ligados", LIVE))
}

// ---------- rooms ----------

/// A: a header with the room and who is in; the stage edge to edge in its column; people as a strip.
fn sala_a(app: &App) -> El {
    let strip = people(app).into_iter().fold(row().gap(18.0).center_y(), |r, (name, me, muted, speaking)| {
        let caption = row().gap(4.0).center_y().child(label(if me { "Você" } else { name }, 12.0, theme::DIM()));
        let caption = if muted { caption.child(theme::icon(icons::MIC_OFF, 12.0, theme::RED())) } else { caption };
        r.child(col().gap(5.0).items_center().child(avatar(name, 40.0, speaking)).child(caption))
    });
    let stage = col().grow(1.0).w(0.0).h_full().padding(14.0).gap(12.0).child(el().w_full().grow(1.0).min_h(0.0).child(screen_tile(app, 14.0))).child(row().w_full().h(70.0).justify_center().child(strip));
    let body = row().w_full().grow(1.0).min_h(0.0).child(stage).child(el().w(1.0).h_full().fill(theme::LINE())).child(chat_column(app, 300.0));
    col().w_full().h_full().fill(theme::BG()).child(header(app)).child(theme::rule()).child(body).child(theme::rule()).child(el().w_full().h(74.0).center_y().child(dock_c(RESTING)))
}

/// B: kall's call grid: the screen and everyone without a video as equal cards; the dock floats.
fn sala_b(app: &App) -> El {
    let card = |name: &str, me: bool, muted: bool, speaking: bool| {
        let card = el().w_full().grow(1.0).min_h(0.0).radius(14.0).fill(hue(name).mix(theme::SURFACE(), 0.75)).center().child(avatar(name, 72.0, false)).child(name_chip(if me { "Você" } else { name }, muted).pin(Some(12.0), None, None, Some(12.0)));
        if speaking { card.border(2.0, theme::GREEN()) } else { card.border(1.0, theme::LINE()) }
    };
    let others = people(app).into_iter().filter(|(name, ..)| *name != "Bruno Lima").fold(col().w(330.0).h_full().gap(12.0), |c, (name, me, muted, speaking)| c.child(card(name, me, muted, speaking)));
    let grid = row().w_full().h_full().gap(12.0).child(el().grow(1.0).w(0.0).h_full().child(screen_tile(app, 14.0))).child(others);
    let top = row()
        .w_full()
        .h(48.0)
        .px(18.0)
        .gap(10.0)
        .center_y()
        .child(theme::icon(icons::OUTPUT, 18.0, theme::GREEN()))
        .child(strong("festa-do-cs", 15.0, theme::TEXT()))
        .child(chip("3 conectados", theme::GREEN()))
        .child(el().grow(1.0))
        .child(label("1080p · 60 fps", 12.0, theme::FAINT()))
        .child(el().size(32.0, 32.0).center().radius(8.0).fill(theme::SURFACE_2()).child(theme::icon(icons::CHEVRON_LEFT, 15.0, theme::TEXT())));
    let stage = el().w_full().grow(1.0).min_h(0.0).px(16.0).pb(16.0).child(grid).child(row().w_full().justify_center().pin(Some(0.0), None, Some(0.0), Some(30.0)).child(dock_a(RESTING)));
    col().w_full().h_full().fill(theme::BG()).child(top).child(stage)
}

/// C: the video fills the window; the room, the people and the dock float over it and fade away
/// while the cursor rests.
fn sala_c(app: &App) -> El {
    let faces = people(app).into_iter().fold(row().gap(-8.0), |r, (name, _, _, speaking)| r.child(avatar(name, 30.0, speaking).border(2.0, Color::BLACK.alpha(0.6))));
    let top_left = row().px(10.0).py(8.0).gap(10.0).center_y().radius(14.0).fill(Color::BLACK.alpha(0.5)).backdrop_blur(12.0).child(text("festa-do-cs").font(theme::mono(14.0, 600.0)).color(Color::WHITE)).child(faces);
    let preview = row()
        .px(12.0)
        .py(10.0)
        .gap(10.0)
        .center_y()
        .max_w(320.0)
        .radius(14.0)
        .fill(Color::BLACK.alpha(0.5))
        .backdrop_blur(12.0)
        .child(avatar("Bruno Lima", 28.0, false))
        .child(col().gap(2.0).child(strong("Bruno Lima", 12.0, Color::WHITE)).child(label("cheguei, já tô no Discord", 13.0, Color::WHITE.alpha(0.85)).wrap().shrink()));
    let dock = row().px(10.0).py(8.0).radius(30.0).fill(Color::BLACK.alpha(0.5)).backdrop_blur(14.0).child(dock_glass());
    el().w_full()
        .h_full()
        .fill(theme::VIDEO())
        .child(video(app))
        .child(top_left.pin(Some(16.0), Some(16.0), None, None))
        .child(row().gap(8.0).pin(None, Some(16.0), Some(16.0), None).child(glass(icons::COPY)).child(glass(icons::DOTS)))
        .child(preview.pin(None, None, Some(16.0), Some(100.0)))
        .child(row().w_full().justify_center().pin(Some(0.0), None, Some(0.0), Some(22.0)).child(dock))
}

fn dock_glass() -> El {
    let mut r = row().gap(6.0).center_y();
    for (i, (paths, off, _)) in glyphs(RESTING).into_iter().enumerate() {
        r = r.child(el().size(46.0, 46.0).center().radius(23.0).fill(if off { theme::RED().alpha(0.25) } else { Color::WHITE.alpha(0.12) }).child(theme::icon(paths, 20.0, if off { theme::RED() } else { Color::WHITE })));
        if i == 0 {
            r = r.child(el().w(1.0).h(24.0).fill(Color::WHITE.alpha(0.2)));
        }
    }
    r.child(el().w(1.0).h(24.0).fill(Color::WHITE.alpha(0.2))).child(el().size(46.0, 46.0).center().radius(23.0).fill(theme::DANGER()).child(theme::icon(icons::LEAVE, 20.0, Color::WHITE)))
}

// ---------- people ----------

fn people_stage(app: &App, rail: El, rail_h: f32, title: &str) -> El {
    let stage = el().w_full().grow(1.0).min_h(0.0).radius(12.0).fill(theme::VIDEO()).border(1.0, theme::LINE()).center().child(label("palco", 13.0, theme::FAINT()));
    let _ = app;
    col().w_full().h_full().padding(20.0).gap(10.0).fill(theme::BG()).child(label(title, 13.0, theme::DIM())).child(stage).child(el().w_full().h(rail_h).child(rail))
}

/// A: the rail keeps its cards, in each person's colour, with the name chip and the speaking border.
fn pessoas_a(app: &App) -> El {
    let rail = people(app).into_iter().fold(row().gap(10.0), |r, (name, me, muted, speaking)| {
        let card = el().size(190.0, 106.0).radius(12.0).fill(hue(name).mix(theme::SURFACE(), 0.7)).center().child(avatar(name, 48.0, false)).child(name_chip(if me { "Você" } else { name }, muted).pin(Some(8.0), None, None, Some(8.0)));
        r.child(if speaking { card.border(2.0, theme::GREEN()) } else { card.border(1.0, theme::LINE()) })
    });
    people_stage(app, row().w_full().justify_center().child(rail), 110.0, "Trilho com cartões: a cor de cada pessoa, nome e microfone no canto, borda verde em quem fala")
}

/// B: no cards: faces and names in a 72 px strip, so the stage gets ~40 px more.
fn pessoas_b(app: &App) -> El {
    let rail = people(app).into_iter().fold(row().gap(22.0).center_y(), |r, (name, me, muted, speaking)| {
        let mut face = avatar(name, 44.0, speaking);
        if muted {
            face = face.child(el().size(18.0, 18.0).center().radius(9.0).fill(theme::DANGER()).border(2.0, theme::BG()).child(theme::icon(icons::MIC_OFF, 11.0, Color::WHITE)).pin(None, None, Some(-4.0), Some(-4.0)));
        }
        r.child(col().gap(5.0).items_center().child(face).child(label(if me { "Você" } else { name }, 12.0, if speaking { theme::GREEN() } else { theme::DIM() })))
    });
    people_stage(app, row().w_full().justify_center().child(rail), 72.0, "Faixa de rostos: sem cartões, o palco ganha altura; o nome fica verde em quem fala")
}

// ---------- menus ----------

/// The real room (dock and all) dimmed under a menu placed over the stage.
fn over_stage(app: &App, menu: El) -> El {
    el().w_full().h_full().child(room::view(app)).child(menu.pin(Some(520.0), Some(170.0), None, None))
}

fn menu_box(content: El, width: f32) -> El {
    content.w(width).padding(8.0).radius(14.0).fill(theme::SURFACE()).border(1.0, theme::LINE_2()).shadow(10.0, 30.0, Color::BLACK.alpha(0.45))
}

fn menu_item(paths: &[&str], caption: &str, color: Color) -> El {
    row().w_full().px(10.0).py(9.0).gap(10.0).center_y().radius(8.0).child(theme::icon(paths, 17.0, color)).child(label(caption, 13.0, color))
}

/// A: the participant menu as kall's: who, then the volume as a − 80% + pill, then actions with icons.
fn peer_menu(_app: &App) -> El {
    let who = row().px(8.0).py(6.0).gap(10.0).center_y().child(avatar("Bruno Lima", 36.0, false)).child(col().gap(1.0).child(strong("Bruno Lima", 14.0, theme::TEXT())).child(label("compartilhando a tela", 12.0, theme::FAINT())));
    let step = |paths: &[&str]| el().size(30.0, 30.0).center().radius(15.0).fill(theme::SURFACE_2()).child(theme::icon(paths, 14.0, theme::TEXT()));
    let volume = row().w_full().px(8.0).py(6.0).gap(8.0).center_y().child(theme::icon(icons::OUTPUT, 17.0, theme::DIM())).child(label("Volume", 13.0, theme::TEXT()).grow(1.0)).child(step(icons::CHEVRON_DOWN)).child(el().w(48.0).center().child(strong("80%", 13.0, theme::TEXT()))).child(step(icons::CHEVRON_UP));
    menu_box(
        col()
            .gap(2.0)
            .child(who)
            .child(el().h(4.0))
            .child(volume)
            .child(menu_item(icons::OUTPUT_OFF, "Silenciar para mim", theme::TEXT()))
            .child(menu_item(icons::CAMERA_OFF, "Ocultar o vídeo para mim", theme::TEXT()))
            .child(menu_item(icons::FLOAT, "Abrir em janela flutuante", theme::TEXT()))
            .child(theme::rule())
            .child(el().px(10.0).pt(8.0).pb(4.0).child(label("Só muda o que você vê e ouve.", 11.0, theme::FAINT()))),
        270.0,
    )
}

fn segmented(options: &[&str], picked: usize) -> El {
    options.iter().enumerate().fold(row().w_full().padding(3.0).gap(3.0).radius(10.0).fill(theme::BG()), |r, (i, o)| {
        let cell = el().grow(1.0).w(0.0).py(7.0).center().radius(7.0).child(label(*o, 13.0, if i == picked { theme::TEXT() } else { theme::DIM() }));
        r.child(if i == picked { cell.fill(theme::SURFACE_2()).border(1.0, theme::LINE_2()) } else { cell })
    })
}

/// B: the transmission menu as preset cards and segmented controls instead of rows with chevrons.
fn share_menu() -> El {
    let preset = |paths: &[&str], title: &str, detail: &str, on: bool| {
        let card = col().grow(1.0).w(0.0).padding(10.0).gap(4.0).radius(10.0).fill(if on { theme::ACCENT().alpha(0.12) } else { theme::SURFACE_2() }).child(theme::icon(paths, 18.0, if on { theme::ACCENT() } else { theme::TEXT() })).child(strong(title, 13.0, theme::TEXT())).child(label(detail, 11.0, theme::DIM()));
        if on { card.border(1.0, theme::ACCENT()) } else { card.border(1.0, theme::LINE()) }
    };
    let field = |title: &str, control: El| col().w_full().gap(6.0).child(label(title, 12.0, theme::DIM())).child(control);
    menu_box(
        col()
            .padding(6.0)
            .gap(14.0)
            .child(row().w_full().center_y().child(strong("Transmissão", 15.0, theme::TEXT()).grow(1.0)).child(chip("ao vivo", theme::GREEN())))
            .child(row().w_full().gap(8.0).child(preset(icons::SCREEN, "Jogo", "60 fps, fluido", false)).child(preset(icons::CAMERA_ON, "Vídeo", "30 fps, nítido", true)).child(preset(icons::COPY, "Texto", "15 fps, para ler", false)))
            .child(field("Quadros por segundo", segmented(&["15", "30", "60"], 1)))
            .child(field("Se a rede piorar", segmented(&["Manter fluidez", "Manter nitidez"], 1)))
            .child(field("Bitrate", segmented(&["Auto", "4 Mb", "8 Mb", "12 Mb"], 0)))
            .child(label("Muda na hora, sem reiniciar a transmissão.", 11.0, theme::FAINT())),
        360.0,
    )
}

/// C: a device picker with the choice marked by a radio and a live level under the microphone.
fn device_menu() -> El {
    let device = |name: &str, on: bool| {
        let radio = el().size(16.0, 16.0).radius(8.0).border(if on { 5.0 } else { 1.5 }, if on { theme::ACCENT() } else { theme::LINE_2() });
        row().w_full().px(10.0).py(8.0).gap(10.0).center_y().radius(8.0).fill(if on { theme::SURFACE_2() } else { Color::TRANSPARENT }).child(radio).child(label(name, 13.0, theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0))
    };
    let meter = (0..24).fold(row().gap(2.0).center_y(), |r, i| r.child(el().w(6.0).h(10.0).radius(2.0).fill(if i < 14 { theme::GREEN() } else { theme::LINE() })));
    menu_box(
        col()
            .gap(2.0)
            .child(el().px(10.0).py(6.0).child(strong("Microfone", 13.0, theme::TEXT())))
            .child(device("Padrão do Windows", false))
            .child(device("Microfone (HyperX Cloud II)", true))
            .child(device("Microfone (Realtek)", false))
            .child(el().px(10.0).pt(10.0).pb(6.0).child(col().gap(6.0).child(label("Nível agora", 11.0, theme::FAINT())).child(meter)))
            .child(theme::rule())
            .child(menu_item(icons::OUTPUT, "Testar som de saída", theme::TEXT())),
        300.0,
    )
}

// ---------- notices ----------

fn toast(paths: &[&str], color: Color, title: &str, detail: Option<&str>) -> El {
    let mut text_col = col().gap(2.0).child(strong(title, 13.0, theme::TEXT()));
    if let Some(detail) = detail {
        text_col = text_col.child(label(detail, 12.0, theme::DIM()).wrap().shrink());
    }
    row()
        .px(14.0)
        .py(11.0)
        .gap(11.0)
        .center_y()
        .max_w(420.0)
        .radius(14.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE_2())
        .shadow(8.0, 24.0, Color::BLACK.alpha(0.4))
        .child(el().size(28.0, 28.0).center().radius(14.0).fill(color.alpha(0.16)).child(theme::icon(paths, 15.0, color)))
        .child(text_col.shrink())
}

const CHECK: &[&str] = &["M5 12l5 5L20 7"];

/// A: one pill at the top centre, coloured by what happened (green done, red failed).
fn aviso_a(app: &App) -> El {
    el().w_full().h_full().child(room::view(app)).child(row().w_full().justify_center().pin(Some(0.0), Some(16.0), Some(0.0), None).child(toast(CHECK, theme::GREEN(), "Link da sala copiado", None)))
}

/// B: a stack at the bottom left over the stage, each with a title and what to do.
fn aviso_b(app: &App) -> El {
    let stack = col().gap(8.0).child(toast(CHECK, theme::GREEN(), "Link da sala copiado", Some("Cole no Discord para chamar alguém."))).child(toast(icons::WARNING, theme::AMBER(), "A rede de Bruno está instável", Some("A tela dele pode travar por alguns segundos.")));
    el().w_full().h_full().child(room::view(app)).child(stack.pin(Some(20.0), None, None, Some(190.0)))
}

// ---------- dialogs ----------

fn dimmed(app: &App, over: El) -> El {
    el().w_full().h_full().child(room::view(app)).child(col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::BLACK.alpha(0.6)).center().child(over))
}

/// A: a modal with an icon, a short title, the why, and the buttons named after what they do.
fn dialogo_a(app: &App) -> El {
    let panel = col()
        .w(400.0)
        .padding(24.0)
        .gap(14.0)
        .radius(16.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE_2())
        .child(el().size(44.0, 44.0).center().radius(22.0).fill(theme::AMBER().alpha(0.15)).child(theme::icon(icons::WARNING, 22.0, theme::AMBER())))
        .child(strong("Descartar a mensagem?", 18.0, theme::TEXT()))
        .child(label("Você escreveu algo na conversa que ainda não foi enviado. Ao sair da sala, o texto se perde.", 14.0, theme::DIM()).wrap().shrink())
        .child(row().w_full().pt(6.0).gap(8.0).justify_end().child(ghost("Continuar na sala")).child(danger("Sair e descartar")));
    dimmed(app, panel)
}

/// B: no modal: a small confirmation above the leave button, the room stays visible.
fn dialogo_b(app: &App) -> El {
    let pop = col()
        .w(300.0)
        .padding(16.0)
        .gap(10.0)
        .radius(14.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE_2())
        .shadow(10.0, 30.0, Color::BLACK.alpha(0.45))
        .child(strong("Sair da sala?", 15.0, theme::TEXT()))
        .child(label("A mensagem que você não enviou será descartada.", 13.0, theme::DIM()).wrap().shrink())
        .child(row().w_full().gap(8.0).justify_end().child(ghost("Ficar")).child(danger("Sair")));
    el().w_full().h_full().child(room::view(app)).child(pop.pin(None, None, Some(12.0), Some(76.0)))
}

/// C: "Algo deu errado?" as a side sheet: the room stays visible while you describe it.
fn dialogo_c(app: &App) -> El {
    let reasons = ["A tela travou", "Sem áudio", "Não consegui entrar", "Outro"].iter().enumerate().fold(row().gap(6.0).flex_wrap(), |r, (i, c)| {
        r.child(el().px(10.0).py(6.0).radius(14.0).fill(if i == 0 { theme::ACCENT().alpha(0.15) } else { theme::SURFACE_2() }).border(1.0, if i == 0 { theme::ACCENT() } else { theme::LINE() }).child(label(*c, 12.0, theme::TEXT())))
    });
    let sheet = col()
        .w(360.0)
        .h_full()
        .padding(22.0)
        .gap(14.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE_2())
        .child(row().w_full().center_y().child(strong("Algo deu errado?", 18.0, theme::TEXT()).grow(1.0)).child(theme::icon(&["M6 6l12 12M18 6 6 18"], 18.0, theme::DIM())))
        .child(label("O que aconteceu?", 13.0, theme::DIM()))
        .child(reasons)
        .child(el().w_full().h(120.0).padding(12.0).radius(10.0).fill(theme::BG()).border(1.0, theme::LINE()).child(label("Conte com suas palavras (opcional)", 13.0, theme::FAINT())))
        .child(label("Vai junto o fim do registro do app, sem seu nome nem a sala.", 12.0, theme::FAINT()).wrap().shrink())
        .child(el().grow(1.0))
        .child(row().w_full().gap(8.0).justify_end().child(ghost("Cancelar")).child(primary("Enviar")));
    el().w_full().h_full().child(room::view(app)).child(col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::BLACK.alpha(0.35))).child(sheet.pin(None, Some(0.0), Some(0.0), Some(0.0)))
}

// ---------- join ----------

fn input(paths: &[&str], value: &str, h: f32) -> El {
    row().w_full().h(h).px(14.0).gap(10.0).center_y().radius(10.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE()).child(theme::icon(paths, 18.0, theme::DIM())).child(label(value, 15.0, theme::TEXT()))
}

fn recent_list(app: &App) -> El {
    app.rooms.iter().fold(col().w_full().gap(6.0), |c, r| {
        let star = if r.favorite { theme::filled(icons::STAR, 15.0, theme::AMBER()) } else { theme::icon(&[icons::STAR], 15.0, theme::FAINT()) };
        c.child(
            row()
                .w_full()
                .px(12.0)
                .py(10.0)
                .gap(10.0)
                .center_y()
                .radius(10.0)
                .fill(theme::SURFACE_2())
                .child(star)
                .child(text(r.id.clone()).font(theme::mono(14.0, 500.0)).color(theme::TEXT()).grow(1.0))
                .child(label("Entrar", 13.0, theme::ACCENT()))
                .child(theme::icon(icons::CHEVRON_RIGHT, 14.0, theme::ACCENT())),
        )
    })
}

/// A: two columns: who we are on the left, the form and the recent rooms on the right.
fn entrada_a(app: &App, logo: &rune::Pixels) -> El {
    let brand = col()
        .w_frac(0.45)
        .h_full()
        .padding(48.0)
        .gap(18.0)
        .linear_gradient(135.0, [(0.0, theme::OWN_BUBBLE().mix(theme::BG(), 0.35)), (1.0, theme::BG())])
        .child(el().size(112.0, 87.0).pixels(logo))
        .child(el().grow(1.0))
        .child(strong("Sua tela na call dos amigos, sem conta e sem instalar nada do outro lado.", 30.0, Color::WHITE).wrap().shrink())
        .child(col().gap(8.0).child(label("•  Jogo a 60 fps com o áudio do aplicativo", 14.0, Color::WHITE.alpha(0.8))).child(label("•  Entra quem tiver o código ou o link", 14.0, Color::WHITE.alpha(0.8))).child(label("•  Funciona junto com o Discord", 14.0, Color::WHITE.alpha(0.8))));
    let form = col()
        .w(380.0)
        .gap(12.0)
        .child(strong("Entrar numa sala", 24.0, theme::TEXT()))
        .child(label("Seu nome", 13.0, theme::DIM()))
        .child(input(icons::PERSON, &app.name.text, 46.0))
        .child(label("Código da sala (vazio cria uma nova)", 13.0, theme::DIM()))
        .child(input(icons::HASH, &app.room.text, 46.0))
        .child(el().h(4.0))
        .child(primary("Entrar na sala").w_full())
        .child(el().w_full().py(8.0).center().child(label("Criar sala privada", 14.0, theme::DIM())))
        .child(el().h(8.0))
        .child(label("Recentes", 13.0, theme::DIM()))
        .child(recent_list(app));
    row().w_full().h_full().fill(theme::BG()).child(brand).child(col().grow(1.0).h_full().center().child(form))
}

/// B: no card: one centred column, larger fields, the recent rooms as rows.
fn entrada_b(app: &App, logo: &rune::Pixels) -> El {
    let column = col()
        .w(400.0)
        .gap(12.0)
        .items_center()
        .child(el().size(72.0, 56.0).pixels(logo))
        .child(strong("Participar de uma sala", 26.0, theme::TEXT()))
        .child(label("Cole o código recebido ou deixe vazio para criar.", 14.0, theme::DIM()))
        .child(el().h(10.0))
        .child(input(icons::PERSON, &app.name.text, 50.0))
        .child(input(icons::HASH, &app.room.text, 50.0))
        .child(primary("Entrar na sala").w_full())
        .child(row().w_full().gap(10.0).center_y().child(el().grow(1.0).h(1.0).fill(theme::LINE())).child(label("ou volte para", 12.0, theme::FAINT())).child(el().grow(1.0).h(1.0).fill(theme::LINE())))
        .child(recent_list(app));
    col().w_full().h_full().center().fill(theme::BG()).child(column)
}

/// C: the rooms you use first, as big cards; a new code is the second option.
fn entrada_c(app: &App, logo: &rune::Pixels) -> El {
    let card = |id: &str, favorite: bool, detail: &str| {
        col()
            .w(260.0)
            .h(130.0)
            .padding(16.0)
            .gap(6.0)
            .radius(14.0)
            .fill(theme::SURFACE())
            .border(1.0, if favorite { theme::ACCENT() } else { theme::LINE() })
            .child(row().w_full().center_y().child(text(id.to_owned()).font(theme::mono(16.0, 600.0)).color(theme::TEXT()).grow(1.0)).child(if favorite { theme::filled(icons::STAR, 16.0, theme::AMBER()) } else { theme::icon(&[icons::STAR], 16.0, theme::FAINT()) }))
            .child(label(detail, 12.0, theme::DIM()))
            .child(el().grow(1.0))
            .child(row().gap(6.0).center_y().child(strong("Entrar", 14.0, theme::ACCENT())).child(theme::icon(icons::ARROW, 15.0, theme::ACCENT())))
    };
    let you = row().gap(10.0).center_y().child(avatar(&app.name.text, 32.0, false)).child(label(format!("Você entra como {}", app.name.text), 14.0, theme::TEXT())).child(label("alterar", 13.0, theme::ACCENT()));
    let other = row().w(532.0).gap(8.0).center_y().child(el().grow(1.0).child(input(icons::HASH, "Outro código", 44.0))).child(ghost("Entrar")).child(ghost("Criar sala"));
    let column = col()
        .gap(16.0)
        .items_center()
        .child(el().size(72.0, 56.0).pixels(logo))
        .child(strong(format!("Olá de novo, {}", app.name.text), 26.0, theme::TEXT()))
        .child(you)
        .child(el().h(6.0))
        .child(row().gap(12.0).child(card("festa-do-cs", true, "Favorita · ontem, 3 pessoas")).child(card("4f8a2c1e", false, "Há 3 dias")))
        .child(el().h(6.0))
        .child(other);
    col().w_full().h_full().center().fill(theme::BG()).child(column)
}

// ---------- share wizard (made-up sources only) ----------

/// The same made-up thumbnails as app::sample_wizard; the real wizard stays closed under the mockup.
fn thumb(_app: &App, id: &str, h: f32) -> El {
    let colour = match id {
        "s1" => Some([40u8, 70, 120, 255]),
        "w1" => Some([120, 90, 40, 255]),
        _ => None,
    };
    let pixels = colour.map(|c| {
        let p = rune::Pixels::new();
        p.set(16, 9, c.repeat(16 * 9));
        p
    });
    let base = el().w_full().h(h).radius(8.0).fill(theme::VIDEO()).clip_rounded(8.0);
    match pixels {
        Some(p) => base.child(el().w_full().h_full().pixels(&p)),
        None => base.center().child(label("Sem prévia (minimizada?)", 12.0, theme::FAINT())),
    }
}

fn source_card(app: &App, id: &str, title: &str, picked: bool) -> El {
    let mut card = col().grow(1.0).w(0.0).padding(8.0).gap(8.0).radius(12.0).fill(theme::SURFACE_2()).child(thumb(app, id, 118.0)).child(label(title, 13.0, theme::TEXT()).nowrap().truncate());
    if picked {
        card = card.border(2.0, theme::ACCENT()).child(el().size(22.0, 22.0).center().radius(11.0).fill(theme::ACCENT()).child(theme::icon(CHECK, 13.0, theme::ON_ACCENT())).pin(None, Some(14.0), Some(14.0), None));
    } else {
        card = card.border(1.0, theme::LINE());
    }
    card
}

fn presets(picked: usize) -> El {
    ["Jogo · 60 fps", "Vídeo · 30 fps", "Texto · nítido"].iter().enumerate().fold(row().gap(6.0), |r, (i, c)| {
        r.child(el().px(12.0).py(7.0).radius(16.0).fill(if i == picked { theme::ACCENT().alpha(0.15) } else { theme::SURFACE_2() }).border(1.0, if i == picked { theme::ACCENT() } else { theme::LINE() }).child(label(*c, 13.0, theme::TEXT())))
    })
}

fn audio_row() -> El {
    row().w_full().gap(10.0).center_y().child(theme::icon(icons::OUTPUT, 18.0, theme::DIM())).child(col().grow(1.0).gap(1.0).child(label("Áudio do aplicativo", 14.0, theme::TEXT())).child(label("Só o som de Counter-Strike 2", 12.0, theme::FAINT()))).child(theme::switch(true))
}

/// A: tabs for screens and windows, a grid of big thumbnails, the presets as pills at the bottom.
fn assistente_a(app: &App) -> El {
    let tabs = row().w(260.0).child(segmented(&["Janelas · 2", "Telas · 1"], 0));
    let grid = row().w_full().gap(12.0).child(source_card(app, "w1", "Counter-Strike 2", true)).child(source_card(app, "w2", "Bloco de Notas", false)).child(el().grow(1.0).w(0.0));
    let panel = col()
        .w(720.0)
        .padding(24.0)
        .gap(16.0)
        .radius(18.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE_2())
        .child(row().w_full().center_y().child(strong("O que você quer mostrar?", 20.0, theme::TEXT()).grow(1.0)).child(theme::icon(&["M6 6l12 12M18 6 6 18"], 18.0, theme::DIM())))
        .child(tabs)
        .child(grid)
        .child(theme::rule())
        .child(row().w_full().center_y().child(label("Qualidade", 13.0, theme::DIM()).w(90.0)).child(presets(0)).child(el().grow(1.0)).child(label("Ajustes", 13.0, theme::ACCENT())))
        .child(audio_row())
        .child(row().w_full().gap(8.0).justify_end().child(ghost("Cancelar")).child(primary("Compartilhar Counter-Strike 2")));
    dimmed(app, panel)
}

/// B: the list on the left, a large preview of the pick on the right with its settings.
fn assistente_b(app: &App) -> El {
    let item = |paths: &[&str], title: &str, kind: &str, picked: bool| {
        row().w_full().px(10.0).py(9.0).gap(10.0).center_y().radius(9.0).fill(if picked { theme::ACCENT().alpha(0.14) } else { Color::TRANSPARENT }).child(theme::icon(paths, 17.0, if picked { theme::ACCENT() } else { theme::DIM() })).child(col().grow(1.0).w(0.0).child(label(title, 13.0, theme::TEXT()).nowrap().truncate()).child(label(kind, 11.0, theme::FAINT())))
    };
    let list = col()
        .w(240.0)
        .h_full()
        .padding(10.0)
        .gap(2.0)
        .fill(theme::BG())
        .child(el().px(10.0).py(6.0).child(label("JANELAS", 11.0, theme::FAINT())))
        .child(item(icons::FLOAT, "Counter-Strike 2", "jogo · com áudio", true))
        .child(item(icons::FLOAT, "Bloco de Notas", "janela", false))
        .child(el().px(10.0).pt(12.0).pb(6.0).child(label("TELAS", 11.0, theme::FAINT())))
        .child(item(icons::SCREEN, "Tela 1", "1920 × 1080", false));
    let detail = col()
        .grow(1.0)
        .w(0.0)
        .h_full()
        .padding(20.0)
        .gap(14.0)
        .child(thumb(app, "w1", 250.0))
        .child(strong("Counter-Strike 2", 17.0, theme::TEXT()))
        .child(presets(0))
        .child(audio_row())
        .child(el().grow(1.0))
        .child(row().w_full().gap(8.0).justify_end().child(ghost("Cancelar")).child(primary("Compartilhar")));
    let panel = row().w(820.0).h(520.0).radius(18.0).fill(theme::SURFACE()).border(1.0, theme::LINE_2()).clip_rounded(18.0).child(list).child(el().w(1.0).h_full().fill(theme::LINE())).child(detail);
    dimmed(app, panel)
}

// ---------- tray panel (430×660) ----------

fn round(paths: &[&str], caption: &str, off: bool) -> El {
    let glyph = if off { theme::RED() } else { theme::TEXT() };
    col().gap(6.0).items_center().child(el().size(52.0, 52.0).center().radius(26.0).fill(if off { theme::RED().alpha(0.14) } else { theme::SURFACE_2() }).child(theme::icon(paths, 21.0, glyph))).child(label(caption, 11.0, theme::DIM()))
}

/// A: the room as a card on top, round toggles with captions, people with their colour and a slim volume.
fn painel_a(app: &App) -> El {
    let head = col()
        .w_full()
        .padding(16.0)
        .gap(6.0)
        .radius(14.0)
        .linear_gradient(135.0, [(0.0, theme::OWN_BUBBLE().mix(theme::SURFACE(), 0.55)), (1.0, theme::SURFACE())])
        .border(1.0, theme::LINE())
        .child(row().w_full().gap(8.0).center_y().child(dot(theme::GREEN())).child(label("Conectado", 12.0, theme::GREEN())).child(el().grow(1.0)).child(theme::icon(icons::COPY, 15.0, theme::DIM())))
        .child(text("festa-do-cs").font(theme::mono(20.0, 600.0)).color(theme::TEXT()))
        .child(label("3 pessoas · ninguém compartilhando", 12.0, theme::DIM()));
    let toggles = row().w_full().justify_between().child(round(icons::SCREEN, "Tela", false)).child(round(icons::CAMERA_OFF, "Câmera", true)).child(round(icons::MIC_OFF, "Microfone", true)).child(round(icons::OUTPUT, "Som", false));
    let list = people(app).into_iter().fold(col().w_full().gap(4.0), |c, (name, me, _, speaking)| {
        let mut r = row().w_full().py(6.0).gap(10.0).center_y().child(avatar(name, 30.0, speaking)).child(label(if me { "Você" } else { name }, 14.0, theme::TEXT()).grow(1.0));
        if !me {
            r = r.child(el().w(110.0).child(theme::slider(80, Some(110.0), |_, _, _| {})));
        }
        c.child(r)
    });
    col()
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(18.0)
        .fill(theme::BG())
        .child(head)
        .child(toggles)
        .child(label("Na sala", 12.0, theme::FAINT()))
        .child(list)
        .child(el().grow(1.0))
        .child(row().w_full().gap(8.0).child(ghost("Abrir a sala").grow(1.0)).child(el().size(42.0, 42.0).center().radius(21.0).fill(theme::DANGER()).child(theme::icon(icons::LEAVE, 18.0, Color::WHITE))))
}

/// B: the minimum: share as the one big action, toggles in a row, faces only (volume on click).
fn painel_b(app: &App) -> El {
    let faces = people(app).into_iter().fold(row().gap(14.0), |r, (name, me, muted, speaking)| {
        r.child(col().gap(4.0).items_center().child(avatar(name, 42.0, speaking)).child(label(if me { "Você" } else { name }, 11.0, if muted { theme::RED() } else { theme::DIM() })))
    });
    let small = |paths: &[&str], off: bool| el().grow(1.0).w(0.0).h(44.0).center().radius(12.0).fill(if off { theme::RED().alpha(0.14) } else { theme::SURFACE_2() }).child(theme::icon(paths, 19.0, if off { theme::RED() } else { theme::TEXT() }));
    col()
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(16.0)
        .fill(theme::SURFACE())
        .child(row().w_full().center_y().child(col().gap(2.0).grow(1.0).child(text("festa-do-cs").font(theme::mono(17.0, 600.0)).color(theme::TEXT())).child(row().gap(6.0).center_y().child(dot(theme::GREEN())).child(label("3 na sala", 12.0, theme::DIM())))).child(theme::icon(icons::OPEN, 18.0, theme::DIM())))
        .child(row().w_full().py(16.0).gap(10.0).center().radius(14.0).fill(theme::ACCENT()).child(theme::icon(icons::SCREEN, 22.0, theme::ON_ACCENT())).child(strong("Compartilhar tela", 16.0, theme::ON_ACCENT())))
        .child(label("Vídeo · 30 fps  ·  trocar", 12.0, theme::FAINT()))
        .child(row().w_full().gap(8.0).child(small(icons::CAMERA_OFF, true)).child(small(icons::MIC_OFF, true)).child(small(icons::OUTPUT, false)).child(small(icons::LEAVE, true)))
        .child(theme::rule())
        .child(faces)
        .child(label("Clique em alguém para ajustar o volume.", 12.0, theme::FAINT()))
}
