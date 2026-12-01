//! The join screen as the web #join-screen (desktop-native/src/ui/join.rs): a card with the logo,
//! two fields with icons and the button.
use rune::{El, TextEdit, col, el, row, text, text_input};

use super::icons;
use super::theme::{self, label, strong};
use crate::app::{App, Message, NAME_INPUT, update_label};

pub const ROOM_INPUT: &str = "room-input";

pub fn view(app: &App, logo: &rune::Pixels) -> El {
    let ready = !app.name.text.trim().is_empty();
    let join = el()
        .key("join")
        .w_full()
        .py(12.0)
        .center()
        .radius(8.0)
        .fill(theme::ACCENT())
        .child(row().gap(6.0).center_y().child(strong("Entrar na sala", 14.0, theme::ON_ACCENT())).child(theme::icon(icons::ARROW, 18.0, theme::ON_ACCENT())));
    let join = if ready { theme::button(join.hover_fill(theme::ACCENT_HOVER()), Some(Message::Join)) } else { join.opacity(0.5) };
    // .btn-ghost: a long code nobody guesses; only who gets the link comes in.
    let private = el().key("private").w_full().py(10.0).center().radius(8.0).hover_fill(theme::LINE()).child(label("Criar sala privada", 14.0, theme::DIM()));
    let private = theme::button(private, ready.then_some(Message::PrivateRoom));
    // .startup-option: shown in the desktop apps.
    let check = row()
        .gap(9.0)
        .center_y()
        .child(el().size(16.0, 16.0).radius(4.0).border(1.0, if app.autostart { theme::ACCENT() } else { theme::LINE() }).fill(if app.autostart { theme::ACCENT() } else { theme::BG() }).center().child(label(if app.autostart { "✓" } else { "" }, 12.0, theme::ON_ACCENT())))
        .child(label("Iniciar com o sistema e voltar a esta sala", 13.0, theme::TEXT()));
    let check = theme::button(check, Some(Message::ToggleAutostart(!app.autostart)));
    let fields = col()
        .w_full()
        .gap(8.0)
        .pt(2.0)
        .child(label("Seu nome", 14.0, theme::TEXT()))
        .child(field(&app.name, NAME_INPUT, "Como você aparece na sala", icons::PERSON, |app| &mut app.name))
        .child(label("Código da sala", 14.0, theme::TEXT()))
        .child(field(&app.room, ROOM_INPUT, "ex: 4f8a2c1e", icons::HASH, |app| &mut app.room))
        .child(label("Código opcional ao criar uma sala.", 11.0, theme::FAINT()))
        .child(recent_rooms(app))
        .child(check)
        .child(el().w_full().pt(5.0).child(join))
        .child(private);
    // The web's margins: 22 under the logo, 7 under the title, 24 under the description.
    let card = col()
        .w(430.0)
        .padding(28.0)
        .gap(22.0)
        .radius(14.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE())
        .child(el().size(112.0, 87.0).pixels(logo))
        .child(col().gap(7.0).child(strong("Participar de uma sala", 26.0, theme::TEXT())).child(label("Use um código recebido ou deixe vazio para criar uma sala.", 14.0, theme::DIM())))
        .child(fields);
    let mut page = col().gap(12.0).items_center().child(card);
    // A newer release: the same action as the tray's update item.
    if let Some(caption) = update_label(app) {
        let link = el().px(10.0).py(6.0).child(label(caption, 13.0, theme::ACCENT()));
        page = page.child(theme::button(link, (!app.updating).then_some(Message::Update)));
    }
    col().w_full().h_full().center().padding(24.0).fill(theme::BG()).child(page)
}

/// .input-icon: the glyph at 12 px inside a 43 px input padded to 40 px.
fn field(edit: &TextEdit, key: &str, placeholder: &str, glyph: &[&str], bind: fn(&mut App) -> &mut TextEdit) -> El {
    let input = text_input(edit, theme::font(14.0))
        .key(key)
        .single_line()
        .placeholder(placeholder, theme::FAINT())
        .color(theme::TEXT())
        .grow(1.0)
        .on_edit(bind)
        .on_submit(|app: &mut App, tx| crate::dispatch(app, Message::Join, tx));
    row().w_full().h(43.0).pl(12.0).pr(12.0).gap(10.0).center_y().radius(8.0).fill(theme::BG()).border(1.0, theme::LINE()).focus_within_ring(1.0, -1.0, theme::ACCENT()).child(theme::icon(glyph, 18.0, theme::DIM())).child(input)
}

/// .recent-rooms: up to five recent rooms and the favorites, a click joins, the star pins one.
fn recent_rooms(app: &App) -> El {
    let mut chips = row().w_full().gap(6.0).flex_wrap();
    for room in &app.rooms {
        let join = el().pl(10.0).pr(4.0).py(6.0).child(text(room.id.clone()).font(theme::mono(13.0, 400.0)).color(theme::TEXT()));
        let (hint, star) = if room.favorite {
            ("Tirar dos favoritos", theme::filled(icons::STAR, 14.0, theme::AMBER()))
        } else {
            ("Favoritar", theme::icon(&[icons::STAR], 14.0, theme::FAINT()))
        };
        let star = theme::button(el().px(8.0).py(7.0).child(star), Some(Message::ToggleFavoriteRoom(room.id.clone()))).help(hint).help_above();
        let chip = row().center_y().radius(8.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE()).child(theme::button(join, Some(Message::PickRoom(room.id.clone())))).child(star);
        chips = chips.child(chip);
    }
    chips
}
