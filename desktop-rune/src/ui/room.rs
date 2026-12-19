//! Room screen (desktop-native/src/ui/room.rs): the stage with its rail, the chat and the dock,
//! laid out like the UI v4, and the layers over it (popovers, menus, dialogs, notices).
use std::time::Duration;

use desktop_native::session::{AudioDevice, Participant};
use rune::{Color, El, ScrollSpec, SurfaceFit, col, el, row, text, text_input};

use super::theme::{self, glass_button, label, strong};
use super::{dock, icons, motion};
use crate::app::{App, Message, TileKey, Tone, awake, is_shared, speaking, volume};

pub const CHAT_INPUT: &str = "chat-input";

/// A device list entry; "Padrão" (the system default) is None.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device(pub Option<String>, pub String);

pub fn devices(list: &[AudioDevice]) -> Vec<Device> {
    std::iter::once(Device(None, "Padrão".into())).chain(list.iter().map(|d| Device(Some(d.id.clone()), d.label.clone()))).collect()
}

/// Screens and cameras that are on, and the ones fading out in their slot (app::tick).
fn videos(app: &App) -> Vec<TileKey> {
    let view = &app.view;
    app.video_order.iter().filter(|key| is_shared(view, key) || app.tiles.get(*key).is_some_and(|tile| tile.leaving_since.is_some())).cloned().collect()
}

pub fn view(app: &App) -> El {
    let view = &app.view;
    let local = view.local_socket_id.as_deref();
    let videos = videos(app);
    let focused = app.focused.as_ref().filter(|key| videos.contains(key));
    let main = match (videos.len(), focused) {
        (0, _) => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .gap(6.0)
            .radius(theme::RADIUS)
            .fill(theme::VIDEO())
            .border(1.0, theme::LINE())
            .child(strong("Nenhuma tela compartilhada", 14.0, theme::TEXT()))
            .child(label("Compartilhe sua tela ou aguarde outra pessoa.", 14.0, theme::DIM())),
        (_, Some(key)) => video_tile(app, key, false).grow(1.0).min_h(0.0),
        // .screens-main: an even grid, as square as the count allows.
        (count, None) => {
            let columns = (1..).find(|c| c * c >= count).unwrap_or(1);
            videos.chunks(columns).fold(col().w_full().grow(1.0).min_h(0.0).gap(8.0), |grid, chunk| {
                grid.child(chunk.iter().fold(row().w_full().grow(1.0).min_h(0.0).gap(8.0), |line, key| line.child(video_tile(app, key, false).grow(1.0).w(0.0).h_full())))
            })
        }
    };
    // .screens-rail: in focus mode the focused video and the others, then everyone without a video.
    let without_video: Vec<&Participant> = view.participants.iter().filter(|p| !videos.iter().any(|(peer, _)| *peer == p.socket_id)).collect();
    let rail_moved = app.rail_toggled.map_or(1.0, |at| motion::progress(at, motion::SLIDE));
    let rail_open = if app.rail_hidden { 1.0 - rail_moved } else { rail_moved };
    let rail = if app.rail_hidden || rail_moved < 1.0 {
        // Hiding folds it down to the toggle's 34 px strip and showing unfolds it, empty while it moves.
        el().w_full().h(34.0 + (110.0 - 34.0) * rail_open)
    } else {
        let mut tiles = row().gap(8.0).center_y();
        if let Some(key) = focused {
            tiles = tiles.child(video_tile(app, key, true));
            for key in videos.iter().filter(|other| Some(*other) != focused) {
                tiles = tiles.child(video_tile(app, key, true));
            }
        }
        for p in &without_video {
            tiles = tiles.child(avatar_tile(p, Some(p.socket_id.as_str()) == local, speaking(app, &p.socket_id)));
        }
        let count = without_video.len() + if focused.is_some() { videos.len() } else { 0 };
        // Centered while it fits, scrolled sideways once it does not (safe center, overflow-x).
        let width = count as f32 * (168.0 + 8.0) - 8.0;
        let stage_width = app.size.0 - 20.0 - if app.chat_hidden { 0.0 } else { 300.0 } - 46.0;
        let fitted = if width <= stage_width { row().w_full().justify_center().child(tiles) } else { row().w_full().scroll_x().child(tiles) };
        // The rail keeps 46 px on the right for its toggle, as .screens-rail does.
        // Tiles at its top: iced's responsive filled the 110 px, so its center_y never moved them.
        row().w_full().h(110.0).pr(46.0).items_start().child(fitted)
    };
    let (paths, hint) = if app.rail_hidden { (icons::CHEVRON_UP, "Mostrar prévias") } else { (icons::CHEVRON_DOWN, "Ocultar prévias") };
    let toggle = glass_button(paths, 16.0, 32.0, hint, Message::ToggleRail).pin(None, None, Some(6.0), Some(2.0 + (40.0 - 2.0) * rail_open));
    let stage = el().grow(1.0).w(0.0).h_full().padding(10.0).child(col().w_full().h_full().gap(8.0).child(main).child(rail)).child(toggle);

    let chat_moved = app.chat_toggled.map_or(1.0, |at| motion::progress(at, motion::SLIDE));
    let body = if chat_moved < 1.0 {
        // The column slides open or shut as an empty panel; the conversation shows once it is open.
        let width = 300.0 * if app.chat_hidden { 1.0 - chat_moved } else { chat_moved };
        let slide = el().w(300.0).h_full().fill(theme::SURFACE());
        row().w_full().grow(1.0).min_h(0.0).child(stage).child(theme::vrule()).child(el().w(width).h_full().clip_rounded(0.0).child(slide))
    } else if app.chat_hidden {
        let restore = glass_button(icons::CHEVRON_LEFT, 16.0, 32.0, "Mostrar conversa", Message::ToggleChat).pin(None, Some(16.0), Some(16.0), None);
        row().w_full().grow(1.0).min_h(0.0).child(stage).child(restore)
    } else {
        row().w_full().grow(1.0).min_h(0.0).child(stage).child(theme::vrule()).child(el().w(300.0).h_full().child(chat(app)))
    };

    // Like requestFullscreen on the .screen-tile: only that video, edge to edge; Esc or its button leaves.
    let screen = match app.fullscreen.as_ref().filter(|key| videos.contains(key)) {
        Some(key) => video_tile(app, key, false).w_full().h_full(),
        // The dock's bar under a line, on the page background; the pill centred in it.
        None => col().w_full().h_full().child(body).child(theme::rule()).child(row().w_full().h(dock::BAR - 1.0).px(12.0).center_y().child(dock::view(app))),
    };
    // Like the web #app-screen fade-in: the room comes up from the window's background.
    let entered = app.entered.map_or(1.0, |at| motion::progress(at, motion::ROOM));
    let mut layers = el()
        .w_full()
        .h_full()
        .fill(theme::BG())
        .child(screen.opacity(entered))
        .on_pointer_move(|app: &mut App, at: rune::PointerPress| {
            app.cursor = (at.x, at.y);
            app.cursor_moved = Some(std::time::Instant::now());
        })
        .on_layout(|app: &mut App, rect: [f32; 4]| app.size = (rect[2], rect[3]));
    if let Some(popover) = dock::popover(app) {
        layers = layers.child(popover);
    }
    if let Some((peer, camera)) = &app.peer_options {
        // At the click, kept 8 px inside the window (ui.js openContextMenu). The height is the rows it holds.
        let at = app.menu_at.unwrap_or_default();
        let rows = 1 + usize::from(camera.is_some());
        let remote = local != Some(peer.as_str());
        let height = 14.0 + 26.0 + rows as f32 * 33.0 + 30.0 + if remote { 50.0 } else { 0.0 };
        // Rises 4 px into place while its content fades in, like the web .context-menu.
        let shown = app.menu_opened.map_or(1.0, |at| motion::progress(at, motion::POP));
        let x = at.0.min(app.size.0 - 248.0 - 8.0).max(8.0);
        let y = at.1.min(app.size.1 - height - 8.0).max(8.0) + 4.0 * (1.0 - shown);
        let menu = options_menu(app, peer, *camera).opacity(shown).absolute(x, y);
        layers = layers.child(menu.modal_tx(true, |app: &mut App, tx: &mut rune::Tx| crate::dispatch(app, Message::PeerOptions(None), tx)));
    }
    // Modals: the backdrop dims in and the panel's content fades in over it.
    let opened = app.modal_at.map_or(1.0, |at| motion::progress(at, motion::ENTER));
    if let Some(wizard) = &app.wizard {
        // The web #quality-modal: a dimmed room with the panel on top.
        let panel = theme::modal(wizard.view(app.profile, app.advanced, app.share_border).key("share-wizard").padding(24.0).w_full().max_w(720.0).h_full()).opacity(opened);
        layers = layers.child(theme::backdrop(opened).padding(18.0).items_center().child(panel));
    }
    if let Some((_, help)) = app.permission {
        layers = layers.child(theme::backdrop(opened).center().child(super::permission::view(help).opacity(opened)));
    }
    if app.confirm_leave {
        // Proposal "Sair 1": a question over the leave button with everything else dimmed; only that
        // button stays lit. Enter or Sair leaves; Esc, Ficar or a click outside stays.
        let (x, bottom) = dock::leave_spot(app);
        let pop = theme::modal(
            col()
                .key("leave-confirm")
                .w(300.0)
                .padding(16.0)
                .gap(10.0)
                .child(strong("Sair da sala?", 15.0, theme::TEXT()))
                .child(label("A mensagem que você não enviou será descartada.", 13.0, theme::DIM()).wrap().shrink())
                .child(row().w_full().gap(8.0).justify_end().child(theme::secondary("Ficar", theme::TEXT(), Message::CancelLeave)).child(theme::danger("Sair", Message::Leave))),
        )
        .shadow(10.0, 30.0, Color::BLACK.alpha(0.45));
        let pop_x = (x + 48.0 - 300.0).clamp(12.0, (app.size.0 - 312.0).max(12.0));
        let pop = pop.opacity(opened).pin(Some(pop_x), None, None, Some(bottom + 58.0 - 4.0 * (1.0 - opened))).modal_tx(true, |app: &mut App, tx: &mut rune::Tx| crate::dispatch(app, Message::CancelLeave, tx));
        let dim = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::BLACK.alpha(0.6 * opened));
        layers = layers.child(dim).child(dock::leave_button(Some(Message::Leave)).pin(Some(x), None, None, Some(bottom))).child(pop);
    }
    // A restarted game: one question, never an automatic share (app::Follow).
    if let Some(source) = app.follow.as_ref().and_then(|follow| follow.found.as_ref()) {
        let question = label(format!("{} reabriu. Continuar compartilhando?", source.title), 13.0, theme::TEXT()).wrap().shrink().grow(1.0);
        let buttons = row()
            .gap(8.0)
            .child(theme::secondary("Agora não", theme::ACCENT(), Message::FollowDismiss))
            .child(theme::primary("Compartilhar", Some(Message::FollowAccept)));
        let banner = theme::modal(row().px(14.0).py(10.0).gap(12.0).center_y().max_w(560.0).child(question).child(buttons));
        layers = layers.child(row().pin(Some(12.0), Some(64.0), Some(12.0), None).justify_center().child(banner));
    }
    // Floats over the top like the web .notice, without moving the layout; drops 8 px in, fades out at the end.
    if let Some((notice, since, tone)) = app.notice.as_ref().filter(|(_, since, _)| since.elapsed() < Duration::from_secs(6)) {
        let arrived = motion::progress(*since, motion::ENTER);
        let left = Duration::from_secs(6).saturating_sub(since.elapsed()).as_secs_f32() / motion::LEAVE.as_secs_f32();
        let alpha = arrived.min(left.min(1.0));
        // A pill coloured by what happened: green done, amber heads-up, red failed, accent for news.
        let (paths, color) = match tone {
            Tone::Done => (icons::CHECK, theme::GREEN()),
            Tone::Warn => (icons::WARNING, theme::AMBER()),
            Tone::Error => (icons::WARNING, theme::RED()),
            Tone::Info => (icons::INFO, theme::ACCENT()),
        };
        let badge = el().size(26.0, 26.0).center().radius(13.0).fill(color.alpha(0.16)).child(theme::icon(paths, 15.0, color));
        let toast = row()
            .pl(9.0)
            .pr(16.0)
            .py(8.0)
            .gap(10.0)
            .center_y()
            .max_w(560.0)
            .radius(21.0)
            .fill(theme::SURFACE())
            .border(1.0, theme::LINE_2())
            .shadow(8.0, 24.0, Color::BLACK.alpha(0.4))
            .child(badge)
            .child(label(notice.as_str(), 13.0, theme::TEXT()).wrap().shrink());
        layers = layers.child(row().pin(Some(12.0), Some(12.0 - 8.0 * (1.0 - arrived)), Some(12.0), None).justify_center().child(toast.opacity(alpha)));
    }
    layers
}

/// The conversation column (proposal "Sala A2"): the room on its title row, people, messages and
/// the composer, flush against the window's right edge.
fn chat(app: &App) -> El {
    let local = app.view.local_socket_id.as_deref();
    // .chat: avatar, name and time over the bubble; ours on the right with the accent avatar.
    let mut messages = col().w_full().px(10.0).py(15.0).gap(16.0);
    for m in &app.view.messages {
        let own = m.sender_socket_id.is_some() && m.sender_socket_id.as_deref() == local;
        let avatar = el().size(26.0, 26.0).center().radius(13.0).fill(if own { theme::ACCENT() } else { theme::SURFACE_2() }).child(strong(initials(&m.username), 10.0, if own { theme::ON_ACCENT() } else { theme::TEXT() }));
        let header = row().gap(8.0).center_y().child(label(if own { "Você" } else { &m.username }, 11.0, theme::DIM())).child(text(local_time(m.timestamp)).font(theme::mono(10.0, 400.0)).color(theme::FAINT()));
        let bubble = el().px(10.0).py(7.0).radius(8.0).fill(if own { theme::OWN_BUBBLE() } else { theme::SURFACE_2() }).shrink().child(label(m.content.as_str(), 14.0, if own { Color::WHITE } else { theme::TEXT() }).wrap().shrink());
        let body = col().grow(1.0).w(0.0).min_w(0.0).gap(3.0).child(header).child(bubble);
        let body = if own { body.items_end() } else { body.items_start() };
        messages = messages.child(if own { row().w_full().gap(8.0).child(body).child(avatar) } else { row().w_full().gap(8.0).child(avatar).child(body) });
    }
    // The room takes the title row: its code (a private room's 32 characters end in an ellipsis),
    // copy, and the chevron that folds the column away.
    let copy = el().size(30.0, 30.0).center().radius(8.0).fill(theme::SURFACE_2()).hover_fill(theme::HOVER()).border(1.0, theme::LINE()).child(theme::icon(icons::COPY, 15.0, theme::TEXT()));
    let hide = el().size(30.0, 30.0).center().radius(8.0).hover_fill(theme::HOVER()).child(theme::icon(icons::CHEVRON_RIGHT, 16.0, theme::DIM()));
    let header = row()
        .w_full()
        .h(48.0)
        .px(14.0)
        .gap(8.0)
        .center_y()
        .child(text(app.room.text.clone()).font(theme::mono(14.0, 600.0)).color(theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0).min_w(0.0))
        .child(theme::button(copy, Some(Message::CopyRoom)).help("Copiar link da sala").help_above())
        .child(theme::button(hide, Some(Message::ToggleChat)).help("Ocultar conversa").help_above());
    let input = text_input(&app.draft, theme::font(13.0))
        .key(CHAT_INPUT)
        .single_line()
        .placeholder("Mensagem", theme::FAINT())
        .color(theme::TEXT())
        .grow(1.0)
        .on_edit(|app: &mut App| &mut app.draft)
        .on_submit(|app: &mut App, tx| crate::dispatch(app, Message::Send, tx));
    let composer = row().w_full().h(36.0).px(12.0).center_y().radius(8.0).fill(theme::BG()).border(1.0, theme::LINE()).focus_within_ring(1.0, -1.0, theme::ACCENT()).child(input);
    col()
        .w_full()
        .h_full()
        .fill(theme::SURFACE())
        .child(header)
        .child(theme::rule())
        .child(people(app))
        .child(theme::rule())
        .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::stick_bottom()).child(messages))
        .child(theme::rule())
        .child(row().w_full().h(54.0).px(8.0).center_y().child(composer))
}

/// Errors worth a toast. While reconnecting, the dock status says it instead of the raw socket error.
pub fn errors(app: &App) -> Vec<&str> {
    let view = &app.view;
    let reconnecting = view.local_socket_id.is_none() && app.joined;
    // Camera and microphone failures open the permission help instead.
    let audio = if app.mic_attempt { &None } else { &view.audio_error };
    [&view.error, &view.screen_error, &view.extra_error, audio, &view.devices_error].into_iter().skip(usize::from(reconnecting)).filter_map(|e| e.as_deref()).map(super::permission::plain).collect()
}

pub fn status(app: &App) -> (String, Color) {
    let view = &app.view;
    let ended = app.running.as_ref().is_some_and(|r| r.thread.as_ref().is_none_or(|t| t.is_finished()));
    if ended {
        (format!("Desconectado. {}", view.error.as_deref().unwrap_or("")).trim_end().into(), theme::RED())
    } else if view.local_socket_id.is_some() {
        (String::new(), theme::DIM())
    } else if app.joined {
        ("Sem conexão. Tentando reconectar…".into(), theme::RED())
    } else {
        ("Conectando à sala…".into(), theme::DIM())
    }
}

/// HH:MM in the Windows time zone, like toLocaleTimeString("pt-BR") in the web chat.
#[cfg(windows)]
fn local_time(timestamp_ms: i64) -> String {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    // FILETIME counts 100 ns since 1601.
    let ticks = (timestamp_ms.max(0) as u64) * 10_000 + 116_444_736_000_000_000;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: plain out-parameters on the stack.
    let ok = unsafe { FileTimeToSystemTime(&file, &mut utc).is_ok() && SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_ok() };
    if ok { format!("{:02}:{:02}", local.wHour, local.wMinute) } else { String::new() }
}

/// HH:MM in the macOS time zone.
#[cfg(target_os = "macos")]
fn local_time(timestamp_ms: i64) -> String {
    let seconds = (timestamp_ms.max(0) / 1000) as libc::time_t;
    // SAFETY: localtime_r only writes the tm it is given.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&seconds, &mut tm) }.is_null() {
        return String::new();
    }
    format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
}

/// What a tile shows: the video once a frame came, else what it waits for.
fn video_content(app: &App, key: &TileKey, waiting: String) -> El {
    match app.tiles.get(key).filter(|tile| tile.has_frame) {
        _ if app.hidden_videos.contains(key) => el().w_full().h_full().center().child(label("Vídeo oculto", 14.0, theme::DIM())),
        Some(tile) => {
            // The first frame fades in over the tile, the last one out before the tile goes.
            let entering = tile.shown_at.map_or(1.0, |at| motion::progress(at, motion::ENTER));
            let leaving = tile.leaving_since.map_or(0.0, |at| motion::progress(at, motion::LEAVE));
            let video = el().w_full().h_full();
            let video = if super::video::software_gpu() { video.pixels_fit(&tile.pixels, SurfaceFit::Fit) } else { video.native_surface(&tile.surface, SurfaceFit::Fit) };
            video.opacity(entering.min(1.0 - leaving))
        }
        None => el().w_full().h_full().center().child(label(waiting, 12.0, theme::DIM())),
    }
}

/// A screen or camera (.screen-tile); click shows it alone or goes back to the grid.
/// In the rail it is 168×94 with its owner's name, like .screens-rail .tile-name.
fn video_tile(app: &App, key: &TileKey, small: bool) -> El {
    let (raw, camera) = key;
    // An extra screen's tile says which one ("Ana · Chrome"); its owner's controls apply.
    let (owner, extra) = crate::app::tile_owner(raw);
    let peer = &owner.to_owned();
    let local = app.view.local_socket_id.as_deref();
    let own = local == Some(owner);
    let name = app.view.participants.iter().find(|p| &p.socket_id == peer).map_or("…", |p| p.username.as_str());
    let what = extra.and_then(|share| crate::app::share_label(app, owner, share));
    let waiting = format!("Conectando à {} de {name}…", if *camera { "câmera" } else { "tela" });
    let shown_name = match (own, what) {
        (true, Some(what)) => format!("Você · {what}"),
        (false, Some(what)) => format!("{name} · {what}"),
        (true, None) => "Você".to_owned(),
        (false, None) => name.to_owned(),
    };
    let mut tile = el().key(format!("tile-{raw}-{camera}-{small}")).padding(1.0).radius(theme::RADIUS).fill(theme::VIDEO()).clip_rounded(theme::RADIUS).child(video_content(app, key, waiting));
    // Fullscreen is for watching: the name and the controls leave with the cursor, like the web's .awake.
    let shown = small || app.fullscreen.as_ref() != Some(key) || awake(app);
    if small {
        let chip = el().px(6.0).py(1.0).max_w(156.0).radius(6.0).fill(theme::BG().alpha(0.85)).child(label(if extra.is_some() { shown_name.as_str() } else { name }, 11.0, theme::TEXT()).nowrap().truncate());
        tile = tile.child(chip.pin(Some(6.0), None, None, Some(6.0)));
    } else if shown {
        // Whose screen or camera: bottom left, centred on the 34 px controls on the right; ours says Você.
        let chip = el().px(9.0).py(4.0).max_w(240.0).radius(8.0).fill(theme::BG().alpha(0.92)).border(1.0, theme::LINE_2()).child(label(shown_name.as_str(), 12.0, theme::TEXT()).nowrap().truncate());
        tile = tile.child(chip.pin(Some(12.0), None, None, Some(16.0)));
    }
    // "Por que está travando?" (app::Quality): the label, or only the triangle in the rail; a click explains.
    if let Some((problem, caption, explanation)) = app.quality.shown.get(key) {
        let glyph = theme::icon(icons::WARNING, if small { 13.0 } else { 16.0 }, theme::AMBER());
        let content = if small { row().child(glyph) } else { row().gap(6.0).center_y().child(glyph).child(strong(caption.as_str(), 13.0, theme::AMBER())) };
        let chip = content.px(if small { 5.0 } else { 10.0 }).py(if small { 3.0 } else { 6.0 }).radius(8.0).fill(theme::BG().alpha(0.92)).border(1.0, theme::AMBER_LINE());
        let mut bar = row().gap(6.0).center_y().child(theme::button(chip, Some(Message::Explain(explanation.clone()))));
        // The web's .quality-action: our own encoder at its limit, one frame-rate step lighter, live.
        let sending = matches!(problem, desktop_native::quality::Problem::SenderCpu | desktop_native::quality::Problem::SenderBandwidth);
        if let Some(fps) = [30, 15, 10].into_iter().find(|fps| *fps < app.profile.fps).filter(|_| sending && !small) {
            let lighter = desktop_native::share::ShareProfile { fps, ..app.profile };
            let action = el().px(10.0).py(6.0).radius(8.0).fill(theme::BG().alpha(0.92)).hover_fill(theme::HOVER()).border(1.0, theme::LINE_2()).child(label(format!("Usar {fps} qps"), 13.0, theme::TEXT()));
            bar = bar.child(theme::button(action, Some(Message::SetProfile(lighter))));
        }
        let inset = if small { 5.0 } else { 12.0 };
        tile = tile.child(bar.pin(Some(inset), Some(inset), None, None));
    }
    // .screen-tile-controls: fullscreen, floating, the screen's volume and the ⋯ options.
    let mut controls = row().gap(6.0).center_y();
    if !small {
        let (paths, hint) = if app.fullscreen.as_ref() == Some(key) { (icons::EXIT_FULLSCREEN, "Sair da tela cheia") } else { (icons::FULLSCREEN, "Tela cheia") };
        let target = (app.fullscreen.as_ref() != Some(key)).then(|| key.clone());
        controls = controls.child(glass_button(paths, 17.0, 34.0, hint, Message::Fullscreen(target)));
        if !own {
            controls = controls.child(glass_button(icons::FLOAT, 17.0, 34.0, "Janela flutuante", Message::Float(Some(key.clone()))));
        }
    }
    // The screen's .glass-chip volume: a speaker that mutes and a 78 px slider, on someone else's large screen tile.
    if !small && !*camera && !own {
        let level = volume(app, peer, true);
        let (glyph, hint) = if level == 0 { (icons::OUTPUT_OFF, "Ativar áudio da tela") } else { (icons::OUTPUT, "Silenciar áudio da tela") };
        let mute = theme::button(theme::icon(glyph, 17.0, theme::TEXT()), Some(Message::TogglePeerMute(peer.clone(), true))).help(hint).help_above();
        let owner = peer.clone();
        let slider = theme::slider(level, Some(78.0), move |app, value, tx| crate::dispatch(app, Message::Volume(owner.clone(), true, value), tx));
        controls = controls.child(row().h(34.0).px(9.0).gap(6.0).center_y().radius(8.0).fill(theme::BG().alpha(0.92)).border(1.0, theme::LINE_2()).child(mute).child(slider));
    }
    let options = Message::PeerOptions(Some((peer.clone(), Some(*camera))));
    controls = controls.child(if small { options_button(peer, Some(*camera)) } else { glass_button(icons::DOTS, 17.0, 34.0, "Opções", options) });
    if shown {
        let inset = if small { 5.0 } else { 12.0 };
        tile = tile.child(controls.pin(None, None, Some(inset), Some(inset)));
    }
    let focused = app.focused.as_ref() == Some(key);
    let base = if focused { theme::ACCENT() } else { theme::LINE() };
    let tile = tile.border(1.0, base.mix(theme::GREEN(), speaking(app, peer)));
    let tile = if small { tile.size(168.0, 94.0) } else { tile };
    let menu = (peer.clone(), Some(*camera));
    // A right click opens the same menu as the corner button, like the web contextmenu on .screen-tile.
    theme::button(tile, Some(Message::Focus(key.clone()))).on_secondary_press(move |app: &mut App, at: rune::PointerPress, tx: &mut rune::Tx| {
        app.cursor = (at.x, at.y);
        crate::dispatch(app, Message::PeerOptions(Some(menu.clone())), tx);
    })
}

/// button.participant-options
fn options_button(peer: &str, camera: Option<bool>) -> El {
    let square = el().size(28.0, 28.0).center().radius(6.0).fill(theme::SURFACE()).hover_fill(theme::HOVER()).border(1.0, theme::LINE()).child(theme::icon(icons::DOTS, 16.0, theme::TEXT()));
    theme::button(square, Some(Message::PeerOptions(Some((peer.to_owned(), camera)))))
}

/// Someone without a video: a card in their own colour with their initials, the name (and a muted
/// mic) in a chip at the corner, a green border while they speak.
fn avatar_tile(p: &Participant, me: bool, speaking: f32) -> El {
    let hue = theme::hue(&p.username);
    let circle = el().size(42.0, 42.0).center().radius(21.0).fill(hue).child(strong(initials(&p.username), 14.0, Color::WHITE));
    let mut chip = row().px(8.0).py(4.0).gap(5.0).center_y().max_w(150.0).radius(7.0).fill(Color::BLACK.alpha(0.55));
    if p.is_muted {
        chip = chip.child(theme::icon(icons::MIC_OFF, 13.0, theme::RED()));
    }
    let name = if me { "Você".to_owned() } else { p.username.clone() };
    chip = chip.child(label(name, 12.0, Color::WHITE).nowrap().truncate().shrink());
    let tile = el()
        .key(format!("avatar-{}", p.socket_id))
        .size(168.0, 94.0)
        .radius(theme::RADIUS)
        .fill(hue.mix(theme::SURFACE(), 0.7))
        .border(if speaking > 0.0 { 2.0 } else { 1.0 }, theme::LINE().mix(theme::GREEN(), speaking.clamp(0.0, 1.0)))
        .child(col().pin(Some(0.0), Some(0.0), Some(0.0), Some(22.0)).center().child(circle))
        .child(chip.pin(Some(6.0), None, None, Some(6.0)))
        .child(options_button(&p.socket_id, None).pin(None, Some(5.0), Some(5.0), None));
    let peer = p.socket_id.clone();
    tile.on_secondary_press(move |app: &mut App, at: rune::PointerPress, tx: &mut rune::Tx| {
        app.cursor = (at.x, at.y);
        crate::dispatch(app, Message::PeerOptions(Some((peer.clone(), None))), tx);
    })
}

/// #participant-context: per-viewer options for one participant, opened by ⋯.
fn options_menu(app: &App, peer: &str, camera: Option<bool>) -> El {
    let name = app.view.participants.iter().find(|p| p.socket_id == peer).map_or("Participante", |p| p.username.as_str());
    let me = app.view.local_socket_id.as_deref() == Some(peer);
    let row_button = |caption: &str, message: Message| theme::menu_row(label(caption, 12.0, theme::TEXT()), message);
    let mut menu = col().w(248.0).padding(7.0).gap(2.0).radius(11.0).fill(theme::SURFACE_2()).border(1.0, theme::LINE_2()).child(el().px(8.0).py(5.0).child(strong(name, 12.0, theme::TEXT())));
    if me {
        menu = menu.child(el().px(8.0).py(4.0).child(label("Use o microfone no dock para alterar seu áudio.", 12.0, theme::DIM()).wrap().shrink()));
    } else {
        // On a screen tile the slider is that screen's audio; elsewhere the person's voice (ui.js openContext).
        let screen = camera == Some(false);
        let level = volume(app, peer, screen);
        let owner = peer.to_owned();
        let slider = theme::slider(level, None, move |app, value, tx| crate::dispatch(app, Message::Volume(owner.clone(), screen, value), tx));
        menu = menu
            .child(el().pt(9.0).px(8.0).pb(4.0).child(label("Volume para você", 11.0, theme::DIM())))
            .child(el().w_full().px(8.0).child(slider))
            .child(row_button(if level == 0 { "Reativar áudio para você" } else { "Silenciar áudio para você" }, Message::TogglePeerMute(peer.to_owned(), screen)));
    }
    if let Some(camera) = camera {
        let key = (peer.to_owned(), camera);
        let caption = if app.hidden_videos.contains(&key) { "Mostrar vídeo para você" } else { "Ocultar vídeo para você" };
        menu = menu.child(row_button(caption, Message::ToggleHideVideo(key)));
    }
    // .context-note: under a line, 10 px and faint.
    menu.child(theme::rule()).child(el().pt(6.0).px(8.0).pb(2.0).child(label("Estas opções afetam apenas sua visualização.", 10.0, theme::FAINT())))
}

/// "Na sala" (the web's .room-people): you first, then the server's order, which never shuffles while people talk.
fn people(app: &App) -> El {
    let local = app.view.local_socket_id.as_deref();
    let mut ordered: Vec<&Participant> = app.view.participants.iter().collect();
    ordered.sort_by_key(|p| Some(p.socket_id.as_str()) != local);
    let rows = ordered.into_iter().fold(col().w_full().gap(2.0), |list, p| list.child(person_row(app, p, Some(p.socket_id.as_str()) == local)));
    let mut section = col()
        .w_full()
        .padding(8.0)
        .gap(4.0)
        .child(label(format!("Na sala · {}", app.view.participants.len()), 12.0, theme::DIM()))
        // Five rows, then it scrolls.
        .child(col().w_full().max_h(5.0 * 32.0).scroll(ScrollSpec::default()).child(rows));
    if app.view.participants.len() == 1 {
        let copy = theme::chip_button(el().px(8.0).py(4.0).child(label("Copiar link", 12.0, theme::TEXT())), Message::CopyRoom);
        section = section.child(row().w_full().center_y().child(label("Só você aqui.", 12.0, theme::DIM()).grow(1.0)).child(copy));
    }
    section
}

/// .person-row: avatar with the speaking ring, name, and the screen (amber while it struggles),
/// camera and muted icons. A click shows their screen, else their camera; ⋯ on hover and a right
/// click open the participant menu.
fn person_row(app: &App, p: &Participant, me: bool) -> El {
    let peer = p.socket_id.clone();
    let (screen, camera) = ((peer.clone(), false), (peer.clone(), true));
    let talking = speaking(app, &peer);
    let avatar = el().size(24.0, 24.0).center().radius(12.0).fill(theme::LINE()).border(2.0, theme::GREEN().alpha(talking.clamp(0.0, 1.0))).child(strong(initials(&p.username), 10.0, theme::TEXT()));
    let name = label(if me { format!("{} (Você)", p.username) } else { p.username.clone() }, 13.0, theme::TEXT()).nowrap().truncate().grow(1.0).w(0.0).min_w(0.0);
    let mut icons_row = row().gap(6.0).center_y();
    if is_shared(&app.view, &screen) {
        icons_row = icons_row.child(theme::icon(icons::SCREEN, 15.0, if app.quality.shown.contains_key(&screen) { theme::AMBER() } else { theme::DIM() }));
    }
    if is_shared(&app.view, &camera) {
        icons_row = icons_row.child(theme::icon(icons::CAMERA_ON, 15.0, theme::DIM()));
    }
    if p.is_muted {
        icons_row = icons_row.child(theme::icon(icons::MIC_OFF, 15.0, theme::RED()));
    }
    let target = [screen, camera].into_iter().find(|key| is_shared(&app.view, key));
    let press = target.as_ref().filter(|key| app.focused.as_ref() != Some(*key)).cloned().map(Message::Focus);
    let mut main = row().key(format!("person-{peer}")).w_full().px(6.0).py(3.0).gap(8.0).center_y().radius(6.0).child(avatar).child(name).child(icons_row);
    if press.is_some() {
        main = main.hover_fill(theme::SURFACE_2());
    }
    let main = match press {
        Some(message) => theme::button(main, Some(message)),
        None => main,
    };
    let main = if target.is_some() { main.help("Mostrar no palco").help_above() } else { main };
    if me {
        return main;
    }
    // ⋯ shows over the icons while the row is hovered.
    let options = options_button(&peer, None).pin(None, Some(0.0), Some(1.0), None).group_opacity(0.0, 1.0);
    el().w_full().hover_group_pointer().child(main).child(options).on_secondary_press(move |app: &mut App, at: rune::PointerPress, tx: &mut rune::Tx| {
        app.cursor = (at.x, at.y);
        crate::dispatch(app, Message::PeerOptions(Some((peer.clone(), None))), tx);
    })
}

/// getUsernameInitials in Util.kt: the first letter of up to two words.
pub fn initials(name: &str) -> String {
    name.split(' ').filter_map(|word| word.chars().next()).take(2).flat_map(char::to_uppercase).collect()
}

/// The floating window (app::set_floating): only `key`'s video, and a way back to the room.
pub fn floating(app: &App, key: &TileKey) -> El {
    let mut stage = el().w_full().h_full().fill(theme::VIDEO()).child(video_content(app, key, "Conectando…".into())).on_pointer_move(|app: &mut App, at: rune::PointerPress| {
        app.cursor = (at.x, at.y);
        app.cursor_moved = Some(std::time::Instant::now());
    });
    // Over a game the window keeps only the video until the cursor comes by (app::awake).
    if awake(app) {
        let owner = crate::app::tile_owner(&key.0).0;
        let name = app.view.participants.iter().find(|p| p.socket_id == owner).map_or("…", |p| p.username.as_str());
        let chip = el().px(6.0).py(1.0).max_w(160.0).radius(6.0).fill(theme::BG().alpha(0.85)).child(label(name, 11.0, theme::TEXT()).nowrap().truncate());
        let back = glass_button(icons::EXIT_FULLSCREEN, 15.0, 30.0, "Voltar para a sala", Message::Float(None));
        stage = stage.child(chip.pin(Some(8.0), None, None, Some(8.0))).child(back.pin(None, Some(8.0), Some(8.0), None));
    }
    stage
}

#[test]
fn initials_take_two_words() {
    assert_eq!(initials("ana maria souza"), "AM");
    assert_eq!(initials("Bruno"), "B");
}
