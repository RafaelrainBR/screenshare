//! #permission-recovery: when the camera or the microphone fails, say why and offer a retry and the
//! system privacy page (desktop-native/src/ui/permission.rs).
use rune::{El, col, row};

use super::theme::{self, label, strong};
use crate::app::Message;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Camera,
    Microphone,
}

/// mediaPermissionHelp, from the engine's error codes instead of the browser's error names.
pub fn help(media: Media, error: &str) -> &'static str {
    match error.split_once(": ").map(|(code, _)| code) {
        Some("PERMISSION_DENIED") => {
            "O acesso foi negado ou bloqueado pelo sistema. Libere o acesso nas configurações de privacidade do sistema (no Windows, ative também \"Permitir que aplicativos da área de trabalho acessem\") e tente novamente."
        }
        _ if error.contains("não encontrada") => "Nenhum dispositivo compatível foi encontrado. Conecte uma câmera ou microfone e tente novamente.",
        _ => match media {
            Media::Camera => "Não foi possível iniciar a câmera. Confira as permissões de privacidade do sistema e tente novamente.",
            Media::Microphone => "Não foi possível iniciar o microfone. Confira as permissões de privacidade do sistema e tente novamente.",
        },
    }
}

/// open_privacy_settings in the Tauri app: apps cannot grant themselves access, so open the OS page.
pub fn open_settings(media: Media) {
    #[cfg(windows)]
    let (opener, page) = ("explorer", match media {
        Media::Camera => "ms-settings:privacy-webcam",
        Media::Microphone => "ms-settings:privacy-microphone",
    });
    #[cfg(target_os = "macos")]
    let (opener, page) = ("open", match media {
        Media::Camera => "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera",
        Media::Microphone => "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
    });
    let _ = std::process::Command::new(opener).arg(page).spawn();
}

/// Drops the engine's "CODE: " prefix before a message reaches a toast, and puts the capture and
/// audio codes that reached users raw into words.
pub fn plain(error: &str) -> &str {
    let rest = match error.split_once(": ") {
        Some((code, rest)) if !code.is_empty() && code.chars().all(|c| c.is_ascii_uppercase() || c == '_') => rest,
        _ => error,
    };
    match rest {
        "window-closed" => "A janela compartilhada foi fechada.",
        "dxgi-capture-failed" | "capture-failed" => "O sistema interrompeu a captura da tela. Compartilhe de novo.",
        "playout device unavailable" | "platform ADM unavailable" | "playout state was not applied" => "A saída de áudio escolhida não está disponível. Escolha outra no dock.",
        _ if rest.starts_with("Internal - ") => "Falha na conexão com um participante. Se a tela dele não aparecer, saia e entre na sala de novo.",
        _ => rest,
    }
}

pub fn view(help: &'static str) -> El {
    let actions = row()
        .gap(8.0)
        .child(theme::primary("Tentar novamente", Some(Message::PermissionRetry)))
        .child(theme::secondary("Abrir configurações", theme::DIM(), Message::PermissionSettings))
        .child(theme::secondary("Depois", theme::DIM(), Message::PermissionClose));
    col()
        .key("permission-recovery")
        .padding(24.0)
        .gap(12.0)
        .max_w(420.0)
        .fill(theme::SURFACE())
        .radius(14.0)
        .border(1.0, theme::LINE())
        .child(strong("Permissão necessária", 21.0, theme::TEXT()))
        .child(label(help, 14.0, theme::TEXT()).wrap().shrink())
        .child(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_codes_map_to_the_web_texts() {
        assert!(help(Media::Camera, "PERMISSION_DENIED: o Windows bloqueou a câmera.").starts_with("O acesso foi negado"));
        assert!(help(Media::Camera, "DEVICE_LOST: câmera não encontrada. Escolha outra no dock.").starts_with("Nenhum dispositivo"));
        assert!(help(Media::Microphone, "DEVICE_LOST: recording device unavailable").starts_with("Não foi possível iniciar o microfone"));
        assert_eq!(plain("DEVICE_LOST: a câmera parou."), "a câmera parou.");
        assert_eq!(plain("window-closed"), "A janela compartilhada foi fechada.");
        assert!(plain("Internal - Failed to set local offer sdp: x").starts_with("Falha na conexão"));
    }
}
