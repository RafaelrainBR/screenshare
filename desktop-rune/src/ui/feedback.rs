//! "Algo deu errado?" (tray menu), like the web's #feedback-dialog: a few words to Sentry, with the
//! end of screenshare.log (crate::telemetry::send_feedback). A side sheet, so the room stays in
//! view while it is described, with ready reasons one click away.
use rune::{Color, El, TextEdit, col, el, row, text_input};

use super::theme::{self, label, strong};
use crate::app::{App, Message};

pub const INPUT: &str = "feedback";

/// Sent as the report's first words.
pub const REASONS: [&str; 5] = ["A tela travou", "Sem áudio", "Não consegui entrar", "Imagem ruim", "Outro"];

const CLOSE: &[&str] = &["M6 6l12 12M18 6 6 18"];

pub fn view(draft: &TextEdit, reason: Option<usize>) -> El {
    let input = text_input(draft, theme::font(14.0))
        .key(INPUT)
        .single_line()
        .placeholder("Conte com suas palavras (opcional)", theme::FAINT())
        .color(theme::TEXT())
        .grow(1.0)
        .on_edit(|app: &mut App| app.feedback.get_or_insert_default())
        .on_submit(|app: &mut App, tx| crate::dispatch(app, Message::SendFeedback, tx));
    let field = row().w_full().h(44.0).px(12.0).center_y().radius(10.0).fill(theme::BG()).border(1.0, theme::LINE()).focus_within_ring(1.0, -1.0, theme::ACCENT()).child(input);
    let reasons = REASONS.iter().enumerate().fold(row().w_full().gap(6.0).flex_wrap(), |line, (i, caption)| {
        let on = reason == Some(i);
        let chip = el()
            .px(11.0)
            .py(6.0)
            .radius(15.0)
            .fill(if on { theme::ACCENT().alpha(0.15) } else { theme::SURFACE_2() })
            .hover_fill(if on { theme::ACCENT().alpha(0.22) } else { theme::HOVER() })
            .border(1.0, if on { theme::ACCENT() } else { theme::LINE() })
            .child(label(*caption, 13.0, theme::TEXT()));
        line.child(theme::button(chip, Some(Message::FeedbackReason(i))))
    });
    let close = theme::button(el().size(30.0, 30.0).center().radius(8.0).hover_fill(theme::HOVER()).child(theme::icon(CLOSE, 17.0, theme::DIM())), Some(Message::Feedback(false)));
    let ready = reason.is_some() || !draft.text.trim().is_empty();
    let actions = row().w_full().gap(8.0).justify_end().child(theme::secondary("Cancelar", theme::DIM(), Message::Feedback(false))).child(theme::primary("Enviar", ready.then_some(Message::SendFeedback)));
    let sheet = col()
        .w(380.0)
        .h_full()
        .padding(24.0)
        .gap(14.0)
        .fill(theme::SURFACE())
        .border(1.0, theme::LINE_2())
        .shadow(0.0, 30.0, Color::BLACK.alpha(0.4))
        .child(row().w_full().center_y().child(strong("Algo deu errado?", 20.0, theme::TEXT()).grow(1.0)).child(close))
        .child(label("O que aconteceu?", 13.0, theme::DIM()))
        .child(reasons)
        .child(field)
        .child(label("Vai junto o fim do registro do app (a pasta de logs), sem seu nome nem a sala.", 12.0, theme::FAINT()).wrap().shrink())
        .child(el().grow(1.0))
        .child(actions);
    // A light veil: the screen behind stays readable, and still takes no clicks or keys.
    col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::BLACK.alpha(0.35)).modal_trap().child(sheet.pin(None, Some(0.0), Some(0.0), Some(0.0)))
}
