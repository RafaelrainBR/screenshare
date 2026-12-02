//! Round 2 (02/12): the current palette, after the first round's feedback.
use super::*;

pub enum Focus {
    Moving,
    Resting,
    Chat,
}

const PENCIL: &[&str] = &["M4 20h4L19 9l-4-4L4 16v4z", "M13 7l4 4"];
const BUBBLE: &[&str] = &["M4 5h16v11H9l-5 4V5z"];
const PLUS: &[&str] = &["M12 5v14M5 12h14"];

/// Pessoas A (approved): cards in each person's colour, the name chip, a green border on who speaks.
fn rail(app: &App, w: f32, h: f32) -> El {
    people(app).into_iter().fold(row().gap(10.0), |r, (name, me, muted, speaking)| {
        let card = el().size(w, h).radius(12.0).fill(hue(name).mix(theme::SURFACE(), 0.7)).center().child(avatar(name, (h * 0.45).min(48.0), false)).child(name_chip(if me { "Você" } else { name }, muted).pin(Some(8.0), None, None, Some(8.0)));
        r.child(if speaking { card.border(2.0, theme::GREEN()) } else { card.border(1.0, theme::LINE()) })
    })
}

#[derive(Clone, Copy)]
struct Look {
    size: f32,
    glyph: f32,
    chevron: f32,
    glass: bool,
}

const FULL: Look = Look { size: 48.0, glyph: 21.0, chevron: 22.0, glass: false };
const COMPACT: Look = Look { size: 40.0, glyph: 18.0, chevron: 18.0, glass: false };
const GLASS: Look = Look { size: 46.0, glyph: 20.0, chevron: 20.0, glass: true };
const GAP: f32 = 8.0;

/// Dock A (approved), refined: one look for the window, a compact one and a glass one over video;
/// `lit` outlines the group whose menu is open.
fn pill(s: DockState, look: Look, lit: Option<usize>) -> El {
    let pad = look.size / 6.0;
    let line = if look.glass { Color::WHITE.alpha(0.2) } else { theme::LINE() };
    let mut pill = row().padding(pad).gap(GAP).center_y().radius(look.size);
    pill = if look.glass { pill.fill(Color::BLACK.alpha(0.5)).backdrop_blur(14.0) } else { pill.fill(theme::SURFACE()).border(1.0, theme::LINE()).shadow(8.0, 24.0, Color::BLACK.alpha(0.35)) };
    for (i, (paths, off, _)) in glyphs(s).into_iter().enumerate() {
        let plain = if look.glass { (Color::WHITE.alpha(0.12), Color::WHITE) } else { (theme::SURFACE_2(), theme::TEXT()) };
        let (fill, glyph) = if off {
            (theme::RED().alpha(if look.glass { 0.25 } else { 0.14 }), theme::RED())
        } else if i == 0 && s.sharing {
            (theme::GREEN().alpha(0.18), theme::GREEN())
        } else {
            plain
        };
        let mut group = row()
            .h(look.size)
            .center_y()
            .radius(look.size / 2.0)
            .fill(fill)
            .child(el().size(look.size, look.size).center().child(theme::icon(paths, look.glyph, glyph)))
            .child(el().w(look.chevron).h(look.size).pr(look.chevron * 0.27).center().child(theme::icon(icons::CHEVRON_DOWN, 12.0, glyph.alpha(0.8))));
        if lit == Some(i) {
            group = group.border(1.5, theme::ACCENT());
        }
        pill = pill.child(group);
        if i == 0 {
            pill = pill.child(el().w(1.0).h(look.size * 0.55).fill(line));
        }
    }
    pill.child(el().w(1.0).h(look.size * 0.55).fill(line)).child(el().size(look.size, look.size).center().radius(look.size / 2.0).fill(theme::DANGER()).child(theme::icon(icons::LEAVE, look.glyph, Color::WHITE)))
}

/// How far right of the pill's centre the main button of group `i` sits.
fn offset(look: Look, i: usize) -> f32 {
    let pad = look.size / 6.0;
    let group = look.size + look.chevron;
    let width = 2.0 * pad + 4.0 * group + 2.0 + look.size + 6.0 * GAP;
    let x = pad + i as f32 * (group + GAP) + if i >= 1 { 1.0 + GAP } else { 0.0 };
    x + look.size / 2.0 - width / 2.0
}

/// `content` centred `by` px right of centre.
fn shifted(content: El, by: f32) -> El {
    let spacer = el().w(2.0 * by.abs());
    if by >= 0.0 { row().child(spacer).child(content) } else { row().child(content).child(spacer) }
}

fn tip(caption: &str) -> El {
    el().px(10.0).py(6.0).radius(8.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE_2()).shadow(6.0, 16.0, Color::BLACK.alpha(0.4)).child(label(caption, 12.0, theme::TEXT()).nowrap())
}

fn case(title: &str, stage_h: f32, over: El) -> El {
    let stage = el().w_full().h(stage_h).radius(12.0).fill(theme::VIDEO()).border(1.0, theme::LINE()).child(col().w_full().gap(10.0).items_center().pin(Some(0.0), None, Some(0.0), Some(14.0)).child(over));
    col().w_full().gap(8.0).child(label(title, 13.0, theme::DIM())).child(stage)
}

pub fn dock_states() -> El {
    let hover = col().gap(10.0).items_center().child(shifted(tip("Ligar microfone · F2"), offset(FULL, 2))).child(pill(RESTING, FULL, None));
    col()
        .w_full()
        .h_full()
        .padding(24.0)
        .gap(20.0)
        .fill(theme::BG())
        .child(case("Em repouso: câmera e microfone desligados ficam vermelhos", 130.0, pill(RESTING, FULL, None)))
        .child(case("Compartilhando (verde) com câmera e microfone ligados", 130.0, pill(LIVE, FULL, None)))
        .child(case("Mouse em cima: a mesma dica de hoje, com o atalho", 170.0, hover))
}

pub fn dock_menu_and_compact() -> El {
    let menu = col().gap(10.0).items_center().child(shifted(device_menu(), offset(FULL, 2))).child(pill(RESTING, FULL, Some(2)));
    col()
        .w_full()
        .h_full()
        .padding(24.0)
        .gap(20.0)
        .fill(theme::BG())
        .child(case("Menu aberto: o grupo fica marcado e o menu nasce em cima dele", 390.0, menu))
        .child(case("Compacta, para janela pequena (40 px em vez de 48)", 120.0, pill(LIVE, COMPACT, None)))
}

fn dock_bar() -> El {
    row().w_full().h(76.0).justify_center().center_y().child(pill(RESTING, FULL, None))
}

/// A1: no header; the room is a small chip over the stage's corner.
pub fn sala_a1(app: &App) -> El {
    let chip = row()
        .px(10.0)
        .py(7.0)
        .gap(9.0)
        .center_y()
        .radius(10.0)
        .fill(Color::BLACK.alpha(0.55))
        .backdrop_blur(12.0)
        .child(text("festa-do-cs").font(theme::mono(14.0, 600.0)).color(Color::WHITE))
        .child(label("3 na sala", 12.0, Color::WHITE.alpha(0.75)))
        .child(theme::icon(icons::COPY, 15.0, Color::WHITE));
    let stage = el().w_full().grow(1.0).min_h(0.0).child(screen_tile(app, 14.0)).child(chip.pin(Some(12.0), Some(12.0), None, None));
    let left = col().grow(1.0).w(0.0).h_full().padding(14.0).gap(12.0).child(stage).child(row().w_full().justify_center().child(rail(app, 170.0, 96.0)));
    let body = row().w_full().grow(1.0).min_h(0.0).child(left).child(el().w(1.0).h_full().fill(theme::LINE())).child(chat_column(app, 300.0));
    col().w_full().h_full().fill(theme::BG()).child(body).child(theme::rule()).child(dock_bar())
}

/// A2: no header; the room takes the chat column's title row, where it is today.
pub fn sala_a2(app: &App) -> El {
    let copy = el().size(30.0, 30.0).center().radius(8.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE()).child(theme::icon(icons::COPY, 15.0, theme::TEXT()));
    let head = row()
        .w_full()
        .h(48.0)
        .px(14.0)
        .gap(8.0)
        .center_y()
        .child(text("festa-do-cs").font(theme::mono(14.0, 600.0)).color(theme::TEXT()))
        .child(chip("3", theme::GREEN()))
        .child(el().grow(1.0))
        .child(copy)
        .child(theme::icon(icons::CHEVRON_RIGHT, 16.0, theme::DIM()));
    let left = col().grow(1.0).w(0.0).h_full().padding(14.0).gap(12.0).child(el().w_full().grow(1.0).min_h(0.0).child(screen_tile(app, 14.0))).child(row().w_full().justify_center().child(rail(app, 170.0, 96.0)));
    let body = row().w_full().grow(1.0).min_h(0.0).child(left).child(el().w(1.0).h_full().fill(theme::LINE())).child(chat_column_head(app, 300.0, head));
    col().w_full().h_full().fill(theme::BG()).child(body).child(theme::rule()).child(dock_bar())
}

fn glass_box(content: El) -> El {
    content.radius(12.0).fill(Color::BLACK.alpha(0.5)).backdrop_blur(12.0)
}

/// C: focus mode, a variation the room switches into: the video fills the window and everything
/// else floats over it while the mouse moves.
pub fn sala_c(app: &App, focus: Focus) -> El {
    let mut screen = el().w_full().h_full().fill(theme::VIDEO()).child(video(app));
    if let Focus::Resting = focus {
        // Only who speaks stays, small, in the corner.
        let speaking = people(app).into_iter().find(|p| p.3).map_or("Bruno Lima", |p| p.0);
        let who = glass_box(row().px(8.0).py(6.0).gap(8.0).center_y().child(avatar(speaking, 24.0, true)).child(label(speaking, 12.0, Color::WHITE)));
        return screen.child(who.pin(Some(16.0), None, None, Some(16.0)));
    }
    let chat_open = matches!(focus, Focus::Chat);
    let room_chip = glass_box(
        row()
            .px(10.0)
            .py(8.0)
            .gap(10.0)
            .center_y()
            .child(text("festa-do-cs").font(theme::mono(14.0, 600.0)).color(Color::WHITE))
            .child(theme::icon(icons::COPY, 15.0, Color::WHITE))
            .child(el().w(1.0).h(18.0).fill(Color::WHITE.alpha(0.2)))
            .child(label("Bruno Lima · tela", 12.0, Color::WHITE.alpha(0.8))),
    );
    let mut chat_button = glass(BUBBLE);
    if !chat_open {
        chat_button = chat_button.child(el().size(18.0, 18.0).center().radius(9.0).fill(theme::ACCENT()).child(strong("2", 10.0, theme::ON_ACCENT())).pin(None, Some(-4.0), Some(-4.0), None));
    }
    let right = if chat_open { 346.0 } else { 16.0 };
    let buttons = row().gap(8.0).child(chat_button).child(glass(icons::EXIT_FULLSCREEN));
    screen = screen.child(room_chip.pin(Some(16.0), Some(16.0), None, None)).child(buttons.pin(None, Some(16.0), Some(right), None));
    if chat_open {
        let faces = people(app).into_iter().fold(row().gap(-6.0), |r, (name, _, _, speaking)| r.child(avatar(name, 24.0, speaking).border(2.0, Color::BLACK.alpha(0.6))));
        let head = row().w_full().h(48.0).px(14.0).gap(10.0).center_y().child(strong("Conversa", 14.0, Color::WHITE).grow(1.0)).child(faces).child(theme::icon(&["M6 6l12 12M18 6 6 18"], 16.0, Color::WHITE.alpha(0.8)));
        let sheet = chat_column_head(app, 330.0, head).fill(Color::BLACK.alpha(0.6)).backdrop_blur(16.0);
        screen = screen.child(sheet.pin(None, Some(0.0), Some(0.0), Some(0.0)));
    } else {
        let cards = people(app).into_iter().fold(col().gap(8.0), |c, (name, me, muted, speaking)| {
            let mut caption = row().gap(4.0).center_y();
            if muted {
                caption = caption.child(theme::icon(icons::MIC_OFF, 12.0, Color::WHITE));
            }
            caption = caption.child(label(if me { "Você" } else { name }, 12.0, Color::WHITE).nowrap());
            let card = col().size(132.0, 74.0).gap(4.0).center().radius(10.0).fill(hue(name).alpha(0.9)).child(strong(room::initials(name), 18.0, Color::WHITE)).child(caption);
            c.child(if speaking { card.border(2.0, theme::GREEN()) } else { card })
        });
        let preview = glass_box(
            row()
                .px(12.0)
                .py(10.0)
                .gap(10.0)
                .center_y()
                .max_w(320.0)
                .child(avatar("Bruno Lima", 28.0, false))
                .child(col().gap(2.0).child(strong("Bruno Lima", 12.0, Color::WHITE)).child(label("cheguei, já tô no Discord", 13.0, Color::WHITE.alpha(0.85)).wrap().shrink())),
        );
        screen = screen.child(cards.pin(None, Some(66.0), Some(16.0), None)).child(preview.pin(Some(16.0), None, None, Some(96.0)));
    }
    let dock_right = if chat_open { 330.0 } else { 0.0 };
    screen.child(row().justify_center().pin(Some(0.0), None, Some(dock_right), Some(20.0)).child(pill(RESTING, GLASS, None)))
}

// ---------- join ----------

/// The avatar with a pencil: the profile's way in (a photo later goes here).
fn face_edit(name: &str, size: f32) -> El {
    let badge = size * 0.36;
    avatar(name, size, false).child(el().size(badge, badge).center().radius(badge / 2.0).fill(theme::SURFACE_2()).border(2.0, theme::BG()).child(theme::icon(PENCIL, badge * 0.5, theme::TEXT())).pin(None, None, Some(-2.0), Some(-2.0)))
}

fn room_card(id: &str, favorite: bool, w: f32) -> El {
    let star = if favorite { theme::filled(icons::STAR, 16.0, theme::AMBER()) } else { theme::icon(&[icons::STAR], 16.0, theme::FAINT()) };
    col()
        .w(w)
        .h(120.0)
        .padding(16.0)
        .gap(6.0)
        .radius(14.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE())
        .child(row().w_full().gap(8.0).center_y().child(text(id.to_owned()).font(theme::mono(15.0, 600.0)).color(theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0)).child(star))
        .child(label(if favorite { "Favorita" } else { "Recente" }, 12.0, theme::DIM()))
        .child(el().grow(1.0))
        .child(row().gap(6.0).center_y().child(strong("Entrar", 14.0, theme::ACCENT())).child(theme::icon(icons::ARROW, 15.0, theme::ACCENT())))
}

fn new_room_card(w: f32) -> El {
    col()
        .w(w)
        .h(120.0)
        .padding(16.0)
        .gap(6.0)
        .radius(14.0)
        .border(1.0, theme::LINE_2())
        .child(el().size(30.0, 30.0).center().radius(15.0).fill(theme::SURFACE_2()).child(theme::icon(PLUS, 16.0, theme::TEXT())))
        .child(el().grow(1.0))
        .child(strong("Nova sala", 14.0, theme::TEXT()))
        .child(label("ou criar sala privada", 12.0, theme::DIM()))
}

fn autostart(app: &App) -> El {
    row().gap(10.0).center_y().child(theme::switch(app.autostart)).child(label("Iniciar com o sistema e voltar a esta sala", 13.0, theme::DIM()))
}

fn code_row(w: f32) -> El {
    row().w(w).gap(8.0).center_y().child(el().grow(1.0).child(input(icons::HASH, "Tem um código? Cole aqui", 46.0))).child(primary("Entrar"))
}

/// C1: a returning user: the profile up top, the rooms as cards, a code underneath.
pub fn entrada_c1(app: &App, logo: &rune::Pixels) -> El {
    let name = app.name.text.as_str();
    let hello = row().gap(16.0).center_y().child(face_edit(name, 64.0)).child(col().gap(4.0).child(strong(format!("Olá de novo, {name}"), 24.0, theme::TEXT())).child(label("Editar perfil", 13.0, theme::ACCENT())));
    let cards = app.rooms.iter().take(2).fold(row().gap(12.0), |r, room| r.child(room_card(&room.id, room.favorite, 180.0))).child(new_room_card(180.0));
    let column = col()
        .gap(18.0)
        .items_center()
        .child(el().size(56.0, 44.0).pixels(logo))
        .child(hello)
        .child(el().h(4.0))
        .child(col().gap(10.0).child(label("Suas salas", 13.0, theme::DIM())).child(cards))
        .child(code_row(564.0))
        .child(autostart(app));
    col().w_full().h_full().center().fill(theme::BG()).child(column)
}

/// C2: the profile as a column of its own (where a photo and other settings can grow), the rooms beside it.
pub fn entrada_c2(app: &App, logo: &rune::Pixels) -> El {
    let name = app.name.text.as_str();
    let profile = col()
        .w(300.0)
        .h_full()
        .padding(32.0)
        .gap(12.0)
        .items_center()
        .fill(theme::SURFACE())
        .child(row().w_full().child(el().size(56.0, 44.0).pixels(logo)))
        .child(el().h(36.0))
        .child(face_edit(name, 96.0))
        .child(strong(name, 22.0, theme::TEXT()))
        .child(label("É assim que te veem na sala", 12.0, theme::FAINT()))
        .child(ghost("Editar perfil"))
        .child(el().grow(1.0))
        .child(theme::rule())
        .child(autostart(app).w_full());
    let cards = app.rooms.iter().take(4).fold(row().gap(12.0).flex_wrap(), |r, room| r.child(room_card(&room.id, room.favorite, 210.0))).child(new_room_card(210.0));
    let rooms = col().grow(1.0).w(0.0).h_full().padding(48.0).gap(16.0).justify_center().child(strong("Suas salas", 24.0, theme::TEXT())).child(cards).child(el().h(8.0)).child(code_row(450.0));
    row().w_full().h_full().fill(theme::BG()).child(profile).child(el().w(1.0).h_full().fill(theme::LINE())).child(rooms)
}

/// C3: the first time: name and avatar first, then the code.
pub fn entrada_c3(app: &App, logo: &rune::Pixels) -> El {
    let name = app.name.text.as_str();
    let column = col()
        .w(400.0)
        .gap(14.0)
        .items_center()
        .child(el().size(56.0, 44.0).pixels(logo))
        .child(strong("Como seus amigos vão te ver?", 24.0, theme::TEXT()))
        .child(face_edit(name, 80.0))
        .child(label("Suas iniciais e uma cor só sua, em todo o app.", 13.0, theme::DIM()))
        .child(el().h(4.0))
        .child(input(icons::PERSON, name, 48.0))
        .child(input(icons::HASH, "Código da sala (vazio cria uma nova)", 48.0))
        .child(primary("Entrar na sala").w_full())
        .child(label("Criar sala privada", 14.0, theme::DIM()))
        .child(autostart(app));
    col().w_full().h_full().center().fill(theme::BG()).child(column)
}

// ---------- tray panel ----------

fn small(paths: &[&str], off: bool) -> El {
    el().grow(1.0).w(0.0).h(44.0).center().radius(12.0).fill(if off { theme::RED().alpha(0.14) } else { theme::SURFACE_2() }).child(theme::icon(paths, 19.0, if off { theme::RED() } else { theme::TEXT() }))
}

fn badge(paths: &[&str], fill: Color) -> El {
    el().size(18.0, 18.0).center().radius(9.0).fill(fill).border(2.0, theme::SURFACE()).child(theme::icon(paths, 10.0, Color::WHITE))
}

/// B, with what the minimum had dropped: who is sharing (and a way to watch), the quality of the
/// next share, everyone's mic and volume. `list` shows people as rows instead of faces.
pub fn painel_b(app: &App, list: bool) -> El {
    let view = &app.view;
    let mic = view.microphone_enabled;
    let camera = crate::app::camera_on(view);
    let output = view.output_enabled;
    let local = view.local_socket_id.as_deref();
    let others: Vec<_> = view.participants.iter().filter(|p| Some(p.socket_id.as_str()) != local).collect();
    let sharer = others.iter().find(|p| view.screen_sharers.contains(&p.socket_id)).map_or("Bruno Lima", |p| p.username.as_str());
    let head = row()
        .w_full()
        .center_y()
        .child(col().gap(2.0).grow(1.0).child(text("festa-do-cs").font(theme::mono(17.0, 600.0)).color(theme::TEXT())).child(row().gap(6.0).center_y().child(dot(theme::GREEN())).child(label(format!("{} na sala", view.participants.len()), 12.0, theme::DIM()))))
        .child(theme::icon(icons::COPY, 17.0, theme::DIM()));
    let share = row().w_full().py(14.0).gap(10.0).center().radius(14.0).fill(theme::ACCENT()).child(theme::icon(icons::SCREEN, 21.0, theme::ON_ACCENT())).child(strong("Compartilhar tela", 15.0, theme::ON_ACCENT()));
    let quality = row().w_full().gap(8.0).center_y().child(label("Qualidade", 12.0, theme::DIM()).w(64.0)).child(el().grow(1.0).w(0.0).child(segmented(&["Jogo", "Vídeo", "Texto"], 1))).child(theme::icon(icons::CHEVRON_RIGHT, 15.0, theme::DIM()));
    let toggles = row()
        .w_full()
        .gap(8.0)
        .child(small(if mic { icons::MIC } else { icons::MIC_OFF }, !mic))
        .child(small(if camera { icons::CAMERA_ON } else { icons::CAMERA_OFF }, !camera))
        .child(small(if output { icons::OUTPUT } else { icons::OUTPUT_OFF }, !output));
    let live = row()
        .w_full()
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(12.0)
        .fill(theme::GREEN().alpha(0.1))
        .border(1.0, theme::GREEN().alpha(0.4))
        .child(avatar(sharer, 34.0, false))
        .child(col().grow(1.0).w(0.0).gap(1.0).child(strong(sharer, 13.0, theme::TEXT())).child(label("compartilhando a tela", 12.0, theme::GREEN())))
        .child(el().px(12.0).py(7.0).radius(8.0).fill(theme::SURFACE_2()).child(label("Assistir", 13.0, theme::TEXT())));
    let people_part = if list {
        people(app).into_iter().fold(col().w_full().gap(2.0), |c, (name, me, muted, speaking)| {
            let mut glyphs = row().gap(6.0).center_y();
            if name == sharer {
                glyphs = glyphs.child(theme::icon(icons::SCREEN, 15.0, theme::GREEN()));
            }
            glyphs = glyphs.child(theme::icon(if muted { icons::MIC_OFF } else { icons::MIC }, 15.0, if muted { theme::RED() } else if speaking { theme::GREEN() } else { theme::DIM() }));
            let mut r = row().w_full().py(5.0).gap(10.0).center_y().child(avatar(name, 30.0, speaking)).child(label(if me { "Você" } else { name }, 13.0, theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0)).child(glyphs);
            if !me {
                r = r.child(el().w(96.0).child(theme::slider(80, Some(96.0), |_, _, _| {})));
            }
            c.child(r)
        })
    } else {
        let faces = people(app).into_iter().enumerate().fold(row().gap(16.0), |r, (i, (name, me, muted, speaking))| {
            let mut face = avatar(name, 44.0, speaking);
            if i == 1 {
                face = face.border(2.0, theme::ACCENT());
            }
            if muted {
                face = face.child(badge(icons::MIC_OFF, theme::DANGER()).pin(None, None, Some(-3.0), Some(-3.0)));
            }
            if name == sharer {
                face = face.child(badge(icons::SCREEN, theme::GREEN().mix(Color::BLACK, 0.2)).pin(None, Some(-3.0), Some(-3.0), None));
            }
            r.child(col().gap(4.0).items_center().child(face).child(label(if me { "Você" } else { name }, 11.0, theme::DIM())))
        });
        let picked = others.first().map_or("Bruno Lima", |p| p.username.as_str());
        let volume = row()
            .w_full()
            .padding(10.0)
            .gap(10.0)
            .center_y()
            .radius(10.0)
            .fill(theme::BG())
            .child(label(format!("Volume de {picked}"), 12.0, theme::DIM()))
            .child(el().grow(1.0).w(0.0).child(theme::slider(80, None, |_, _, _| {})))
            .child(label("80%", 12.0, theme::TEXT()));
        col().w_full().gap(10.0).child(faces).child(volume)
    };
    let leave = el().size(44.0, 44.0).center().radius(22.0).fill(theme::DANGER()).child(theme::icon(icons::LEAVE, 18.0, Color::WHITE));
    col()
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(14.0)
        .fill(theme::SURFACE())
        .child(head)
        .child(share)
        .child(quality)
        .child(toggles)
        .child(theme::rule())
        .child(live)
        .child(label("Na sala", 12.0, theme::FAINT()))
        .child(people_part)
        .child(el().grow(1.0))
        .child(row().w_full().gap(8.0).child(ghost("Abrir a sala").grow(1.0)).child(leave))
}

// ---------- leave ----------

const LEAVE_RIGHT: f32 = 12.0;
const LEAVE_BOTTOM: f32 = 11.0;

/// Dialog B over a dimmed app: the popover and its leave button stay lit. `dock_lit` keeps the
/// whole dock lit instead of only the button.
pub fn sair(app: &App, dock_lit: bool) -> El {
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
    let dim = Color::BLACK.alpha(0.6);
    let mut screen = el().w_full().h_full().child(room::view(app));
    if dock_lit {
        screen = screen.child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(65.0)).fill(dim));
    } else {
        let leave = el().size(42.0, 42.0).center().radius(10.0).fill(theme::SURFACE_2()).border(1.0, theme::RED_LINE()).child(theme::icon(icons::LEAVE, 20.0, theme::RED()));
        screen = screen.child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(dim)).child(leave.pin(None, None, Some(LEAVE_RIGHT), Some(LEAVE_BOTTOM)));
    }
    screen.child(pop.pin(None, None, Some(12.0), Some(76.0)))
}

// ---------- round 3: A2 keeps the people list ----------

fn room_head() -> El {
    let copy = el().size(30.0, 30.0).center().radius(8.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE()).child(theme::icon(icons::COPY, 15.0, theme::TEXT()));
    row()
        .w_full()
        .h(48.0)
        .px(14.0)
        .gap(8.0)
        .center_y()
        .child(text("festa-do-cs").font(theme::mono(14.0, 600.0)).color(theme::TEXT()).grow(1.0))
        .child(copy)
        .child(theme::icon(icons::CHEVRON_RIGHT, 16.0, theme::DIM()))
}

/// The list in each person's colour, folding under its title.
fn colored_people(app: &App) -> El {
    let rows = people(app).into_iter().fold(col().w_full().gap(2.0), |list, (name, me, muted, speaking)| {
        let mut glyphs = row().gap(6.0).center_y();
        if name == "Bruno Lima" {
            glyphs = glyphs.child(theme::icon(icons::SCREEN, 15.0, theme::GREEN()));
        }
        if muted {
            glyphs = glyphs.child(theme::icon(icons::MIC_OFF, 15.0, theme::RED()));
        }
        list.child(row().w_full().px(6.0).py(4.0).gap(10.0).center_y().radius(8.0).child(avatar(name, 28.0, speaking)).child(label(if me { "Você" } else { name }, 13.0, if speaking { theme::GREEN() } else { theme::TEXT() }).nowrap().truncate().grow(1.0).w(0.0)).child(glyphs))
    });
    let title = row().w_full().px(6.0).center_y().child(label(format!("Na sala · {}", app.view.participants.len()), 12.0, theme::DIM()).grow(1.0)).child(theme::icon(icons::CHEVRON_UP, 14.0, theme::DIM()));
    col().w_full().padding(8.0).gap(6.0).child(title).child(rows)
}

/// A2 with the vertical list back: `colored` draws it in the people's colours, else as today.
pub fn sala_a2_list(app: &App, colored: bool) -> El {
    let list = if colored { colored_people(app) } else { room::people(app) };
    let head = col().w_full().child(room_head()).child(theme::rule()).child(list);
    let left = col().grow(1.0).w(0.0).h_full().padding(14.0).gap(12.0).child(el().w_full().grow(1.0).min_h(0.0).child(screen_tile(app, 14.0))).child(row().w_full().justify_center().child(rail(app, 170.0, 96.0)));
    let body = row().w_full().grow(1.0).min_h(0.0).child(left).child(el().w(1.0).h_full().fill(theme::LINE())).child(chat_column_head(app, 300.0, head));
    col().w_full().h_full().fill(theme::BG()).child(body).child(theme::rule()).child(dock_bar())
}
