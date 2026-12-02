//! The join screen (proposal "Entrada C1"): the profile on top (the avatar is its way in; a photo
//! later goes there), the rooms you use as cards with a new room beside them, then a code.
//! Someone without a name or a room yet starts with the name, the avatar following it.
use rune::{Color, El, TextEdit, col, el, row, text, text_input};

use super::icons;
use super::theme::{self, label, strong};
use crate::app::{App, Message, NAME_INPUT, update_label};

pub const ROOM_INPUT: &str = "room-input";

const PENCIL: &[&str] = &["M4 20h4L19 9l-4-4L4 16v4z", "M13 7l4 4"];
const PLUS: &[&str] = &["M12 5v14M5 12h14"];
const CARD_W: f32 = 180.0;
const WIDTH: f32 = 3.0 * CARD_W + 2.0 * 12.0;

/// The person's avatar, with a pencil badge where a press edits the profile.
fn avatar(name: &str, size: f32, pencil: bool) -> El {
    let initials = if name.trim().is_empty() { "?".to_owned() } else { super::room::initials(name) };
    let badge = size * 0.36;
    let badge_el = el().size(badge, badge).center().radius(badge / 2.0).fill(theme::SURFACE_2()).border(2.0, theme::BG()).child(theme::icon(PENCIL, badge * 0.5, theme::TEXT()));
    let face = el().size(size, size).center().radius(size / 2.0).fill(theme::hue(name)).child(strong(initials, size * 0.38, Color::WHITE));
    if pencil { face.child(badge_el.pin(None, None, Some(-2.0), Some(-2.0))) } else { face }
}

pub fn view(app: &App, logo: &rune::Pixels) -> El {
    let name = app.name.text.trim();
    let named = !name.is_empty();
    let returning = named && !app.rooms.is_empty();
    let editing = app.editing_profile || !returning;

    let mut page = col().w(WIDTH).gap(18.0).items_center().child(el().size(72.0, 56.0).pixels(logo));
    if editing {
        // The profile: who you are in the room, the avatar following the name as it is typed.
        let title = if returning { "Seu perfil" } else { "Como seus amigos vão te ver?" };
        let mut profile = col().w_full().gap(12.0).items_center().child(strong(title, 24.0, theme::TEXT())).child(avatar(name, 80.0, false)).child(label("Suas iniciais e uma cor só sua, em todo o app.", 13.0, theme::DIM())).child(field(&app.name, NAME_INPUT, "Seu nome", icons::PERSON, |app| &mut app.name));
        if returning {
            profile = profile.child(theme::primary("Pronto", Some(Message::EditProfile(false))));
        }
        page = page.child(profile);
    } else {
        let edit = theme::button(label("Editar perfil", 13.0, theme::ACCENT()), Some(Message::EditProfile(true)));
        let hello = row().gap(16.0).center_y().child(theme::button(avatar(name, 64.0, true), Some(Message::EditProfile(true))).help("Editar perfil")).child(col().gap(4.0).child(strong(format!("Olá de novo, {name}"), 24.0, theme::TEXT())).child(edit));
        page = page.child(hello);
    }
    if returning && !editing {
        let cards = app.rooms.iter().fold(row().w_full().gap(12.0).flex_wrap(), |line, room| line.child(room_card(&room.id, room.favorite))).child(new_room_card(named));
        page = page.child(col().w_full().gap(10.0).child(label("Suas salas", 13.0, theme::DIM())).child(cards));
    }

    // A code (or nothing, for a new room) and the button.
    let join = el().key("join").h(46.0).px(20.0).center().radius(10.0).fill(theme::ACCENT()).child(strong("Entrar", 14.0, theme::ON_ACCENT()));
    let join = if named { theme::button(join.hover_fill(theme::ACCENT_HOVER()), Some(Message::Join)) } else { join.opacity(0.5) };
    let placeholder = if returning { "Tem um código? Cole aqui" } else { "Código da sala (vazio cria uma nova)" };
    page = page.child(row().w_full().gap(8.0).center_y().child(el().grow(1.0).w(0.0).child(field(&app.room, ROOM_INPUT, placeholder, icons::HASH, |app| &mut app.room))).child(join));
    if !returning || editing {
        // A long code nobody guesses; only who gets the link comes in.
        let private = el().key("private").px(12.0).py(8.0).radius(8.0).hover_fill(theme::HOVER()).child(label("Criar sala privada", 14.0, theme::DIM()));
        page = page.child(theme::button(private, named.then_some(Message::PrivateRoom)));
    }
    let autostart = row().gap(10.0).center_y().child(theme::switch(app.autostart)).child(label("Iniciar com o sistema e voltar a esta sala", 13.0, theme::DIM()));
    page = page.child(theme::button(autostart, Some(Message::ToggleAutostart(!app.autostart))));
    // A newer release: the same action as the tray's update item.
    if let Some(caption) = update_label(app) {
        let link = el().px(10.0).py(6.0).child(label(caption, 13.0, theme::ACCENT()));
        page = page.child(theme::button(link, (!app.updating).then_some(Message::Update)));
    }
    col().w_full().h_full().center().padding(24.0).fill(theme::BG()).child(page)
}

/// A recent or favourite room: its code, the star, and Entrar.
fn room_card(id: &str, favorite: bool) -> El {
    let (hint, star) = if favorite { ("Tirar dos favoritos", theme::filled(icons::STAR, 16.0, theme::AMBER())) } else { ("Favoritar", theme::icon(&[icons::STAR], 16.0, theme::FAINT())) };
    let star = theme::button(el().size(28.0, 28.0).center().radius(7.0).hover_fill(theme::HOVER()).child(star), Some(Message::ToggleFavoriteRoom(id.to_owned()))).help(hint).help_above();
    let card = col()
        .key(format!("room-{id}"))
        .w(CARD_W)
        .h(120.0)
        .padding(16.0)
        .pr(10.0)
        .gap(6.0)
        .radius(14.0)
        .fill(theme::SURFACE())
        .hover_fill(theme::SURFACE_2())
        .border(1.0, theme::LINE())
        .child(row().w_full().gap(6.0).center_y().child(text(id.to_owned()).font(theme::mono(15.0, 600.0)).color(theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0)).child(star))
        .child(label(if favorite { "Favorita" } else { "Recente" }, 12.0, theme::DIM()))
        .child(el().grow(1.0))
        .child(row().gap(6.0).center_y().child(strong("Entrar", 14.0, theme::ACCENT())).child(theme::icon(icons::ARROW, 15.0, theme::ACCENT())));
    theme::button(card, Some(Message::PickRoom(id.to_owned())))
}

/// A new room with a fresh short code; a private one is a link inside.
fn new_room_card(named: bool) -> El {
    let private = theme::button(el().key("private").py(2.0).child(label("ou criar sala privada", 12.0, theme::ACCENT())), named.then_some(Message::PrivateRoom));
    let card = col()
        .key("new-room")
        .w(CARD_W)
        .h(120.0)
        .padding(16.0)
        .gap(6.0)
        .radius(14.0)
        .hover_fill(theme::SURFACE())
        .border(1.0, theme::LINE_2())
        .child(el().size(30.0, 30.0).center().radius(15.0).fill(theme::SURFACE_2()).child(theme::icon(PLUS, 16.0, theme::TEXT())))
        .child(el().grow(1.0))
        .child(strong("Nova sala", 14.0, theme::TEXT()))
        .child(private);
    theme::button(card, named.then_some(Message::NewRoom))
}

fn field(edit: &TextEdit, key: &str, placeholder: &str, glyph: &[&str], bind: fn(&mut App) -> &mut TextEdit) -> El {
    let input = text_input(edit, theme::font(15.0))
        .key(key)
        .single_line()
        .placeholder(placeholder, theme::FAINT())
        .color(theme::TEXT())
        .grow(1.0)
        .on_edit(bind)
        .on_submit(|app: &mut App, tx| crate::dispatch(app, Message::Join, tx));
    row().w_full().h(46.0).px(14.0).gap(10.0).center_y().radius(10.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE()).focus_within_ring(1.0, -1.0, theme::ACCENT()).child(theme::icon(glyph, 18.0, theme::DIM())).child(input)
}
