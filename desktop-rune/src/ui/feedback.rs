//! "Algo deu errado?" (tray menu), like the web's #feedback-dialog: a few words to Sentry, with the
//! end of screenshare.log (crate::telemetry::send_feedback).
use rune::{El, TextEdit, col, row, text_input};

use super::theme::{self, label, strong};
use crate::app::{App, Message};

pub const INPUT: &str = "feedback";

pub fn view(draft: &TextEdit) -> El {
    let input = text_input(draft, theme::font(14.0))
        .key(INPUT)
        .single_line()
        .placeholder("O que aconteceu", theme::FAINT())
        .color(theme::TEXT())
        .grow(1.0)
        .on_edit(|app: &mut App| app.feedback.get_or_insert_default())
        .on_submit(|app: &mut App, tx| crate::dispatch(app, Message::SendFeedback, tx));
    let field = row().w_full().h(40.0).px(10.0).center_y().radius(8.0).fill(theme::BG()).border(1.0, theme::LINE()).child(input);
    let actions = row().w_full().gap(8.0).justify_end().child(theme::primary("Enviar", Some(Message::SendFeedback))).child(theme::secondary("Cancelar", theme::TEXT(), Message::Feedback(false)));
    let panel = theme::modal(
        col()
            .padding(24.0)
            .gap(12.0)
            .w(440.0)
            .child(strong("Algo deu errado?", 21.0, theme::TEXT()))
            .child(label("Conte o que aconteceu. Vai junto o fim do registro do app (a pasta de logs), sem seu nome nem a sala.", 14.0, theme::DIM()).wrap().shrink())
            .child(field)
            .child(actions),
    );
    theme::backdrop(1.0).center().child(panel)
}
