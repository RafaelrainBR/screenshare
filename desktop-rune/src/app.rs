//! The app's state and what each action does: desktop-native/src/main.rs (the iced app) with the
//! iced types swapped for Rune's and a small `Task` of side effects the shell (main.rs) runs.
//! Keep the two in step until the iced app goes (MIGRATION.md).
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Sender, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use desktop_native::{
    LOCAL_CAMERA, LOCAL_SCREEN, VideoSurface, quality,
    session::{AudioControl, ExtraControl, ScreenOptions, ScreenShareInfo, SessionView, UiConnection, run_controlled_with_ui},
    share::{SharePreset, ShareProfile},
};
use rune::{Key, KeyEvent, TextEdit};

use crate::ui::{self, room, wizard::Wizard};
use crate::{shares::{self, LiveShare}, sounds, startup, telemetry, tray, updater};

#[derive(Debug, Clone)]
pub enum Message {
    Join,
    /// With a draft in the chat it asks first, like the web confirm(); again from the dialog it leaves.
    Leave,
    CancelLeave,
    /// #permission-recovery: "Tentar novamente", "Abrir configurações" and "Depois".
    PermissionRetry,
    PermissionSettings,
    PermissionClose,
    Send,
    ToggleCamera,
    CameraDevice(Option<String>),
    ToggleMic,
    ToggleOutput,
    MicDevice(Option<String>),
    OutputDevice(Option<String>),
    OpenWizard,
    CloseWizard,
    Sources(Vec<desktop_native::sources::Source>),
    /// A recent room on the join screen: fill it in and join.
    PickRoom(String),
    /// "Criar sala privada": a 128-bit code nobody guesses, only shared by link.
    PrivateRoom,
    /// A new room with a fresh short code.
    NewRoom,
    /// The profile on the join screen, opened or done.
    EditProfile(bool),
    ToggleFavoriteRoom(String),
    /// The tray's "Compartilhar de novo": a fresh listing, to find the same source again.
    ShareAgain(Vec<desktop_native::sources::Source>),
    /// Following a shared window that closed by itself (Follow).
    FollowPoll,
    FollowSources(Vec<desktop_native::sources::Source>),
    FollowAccept,
    FollowDismiss,
    Thumbnail(String, Option<rune::Pixels>),
    Pick(String),
    ToggleShareAudio,
    /// The 2 s refresh (false) or the "Atualizar" button (true, which also retakes the thumbnails).
    RefreshSources(bool),
    /// A preset or one field from the wizard or the dock menu; reaches a running share live.
    SetProfile(ShareProfile),
    /// Opens a page of the dock's transmission menu, or closes it.
    ShareMenu(Option<ui::profile::Menu>),
    /// Opens the device list above a dock chevron, or closes it.
    DevicePicker(Option<ui::dock::Picker>),
    ToggleAdvanced,
    /// Opens one of the wizard's lists (iced's pick_list), or closes it.
    WizardList(Option<ui::wizard::List>),
    /// Windows or screens in the share wizard.
    WizardTab(desktop_native::sources::SourceKind),
    /// "Sons ao entrar, sair e compartilhar" in the output picker.
    ToggleRoomSounds,
    /// "Enviar estatísticas de uso anônimas" in the output picker.
    ToggleMetrics,
    ToggleShareBorder,
    /// The ⋯ menu of a participant (and of the clicked video, if any), or None to close it.
    PeerOptions(Option<(String, Option<bool>)>),
    Cursor((f32, f32)),
    /// A click on a tile's quality chip: its explanation in the notice.
    Explain(String),
    /// "Algo deu errado?": opens the form (true) or closes it (false).
    Feedback(bool),
    SendFeedback,
    /// A ready reason in "Algo deu errado?", picked or (again) cleared.
    FeedbackReason(usize),
    /// "Silenciar áudio para você": volume to 0 and back; true for the audio of that peer's screen.
    TogglePeerMute(String, bool),
    /// "Volume para você", 0..=100: (peer, screen audio, percent).
    Volume(String, bool, u8),
    ToggleHideVideo(TileKey),
    StartShare,
    /// "Parar tudo": the main share and every extra.
    StopShare,
    /// "Adicionar tela ou janela": the wizard again, for one more share next to the running one.
    AddShare,
    /// Stops one extra share, by id.
    StopExtra(String),
    /// The 🔊 of one share in the dock menu (shares::effective_audio decides what goes out).
    ToggleShareSound(String),
    Tick,
    /// Click on a video: show it alone, or back to the grid.
    Focus(TileKey),
    /// The tile's "Tela cheia" button: that video alone over the whole monitor, or back.
    Fullscreen(Option<TileKey>),
    /// "Janela flutuante": the window shrinks to that video, on top of the game; None goes back.
    Float(Option<TileKey>),
    /// "Ocultar conversa" / "Mostrar conversa".
    ToggleChat,
    /// .strip-toggle: hide or show the rail under the stage.
    ToggleRail,
    /// A tray action from the compact panel's buttons.
    Tray(tray::Action),
    /// The panel lost focus: it hides, like the Tauri panel.
    PanelBlur,
    /// "Mais opções": the full window with the share settings.
    PanelOptions,
    /// "Visualizar tela" / "Visualizar câmera": the full window on that video.
    ViewTile(TileKey),
    CloseRequested,
    CopyRoom,
    /// "Iniciar com o sistema e voltar a esta sala" on the join form.
    ToggleAutostart(bool),
    /// Reads the tray clicks and refreshes its menu.
    TrayPoll,
    /// At launch and every 6 h: a newer native release on GitHub.
    CheckUpdate,
    UpdateFound(Option<updater::Release>),
    /// The tray item or the join screen's link: install it, or open its page.
    Update,
    /// The new version is in place (or its setup is running) and started: quit.
    UpdateStarted(Result<(), String>),
}

/// What the window does for the room window, the tray panel and the floating video (main.rs runs it).
#[derive(Debug, Clone, PartialEq)]
pub enum Win {
    /// The room window again, out of the panel's mode when `was_compact`, focused.
    Show { was_compact: bool },
    /// Tauri's present_window(compact): frameless, fixed, on top, by the tray icon (physical rect).
    Panel { tray: (f64, f64, f64, f64), framed: bool },
    Hide,
    /// On top at 480×270, or back to 1280×780.
    Floating(bool),
    Fullscreen(bool),
}

pub enum Effect {
    Focus(&'static str),
    Window(Win),
    Copy(String),
    Exit,
    /// Work off the UI thread whose message comes back to `update`.
    Spawn(Box<dyn FnOnce() -> Message + Send>),
}

/// iced's Task, as far as this app used it: side effects in order.
#[must_use]
#[derive(Default)]
pub struct Task(pub Vec<Effect>);

impl Task {
    pub fn none() -> Self {
        Task(Vec::new())
    }

    pub fn done(effect: Effect) -> Self {
        Task(vec![effect])
    }

    pub fn chain(mut self, other: Task) -> Self {
        self.0.extend(other.0);
        self
    }

    pub fn batch(tasks: impl IntoIterator<Item = Task>) -> Self {
        Task(tasks.into_iter().flat_map(|task| task.0).collect())
    }

    pub fn focus(id: &'static str) -> Self {
        Task::done(Effect::Focus(id))
    }

    pub fn window(win: Win) -> Self {
        Task::done(Effect::Window(win))
    }

    pub fn exit() -> Self {
        Task::done(Effect::Exit)
    }

    /// A future run to completion on its own thread (reqwest needs a tokio runtime), then `map`.
    pub fn perform<F: std::future::Future + Send + 'static>(future: F, map: impl FnOnce(F::Output) -> Message + Send + 'static) -> Self {
        Task::done(Effect::Spawn(Box::new(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime");
            map(runtime.block_on(future))
        })))
    }

    /// Blocking work on its own thread.
    pub fn blocking(work: impl FnOnce() -> Message + Send + 'static) -> Self {
        Task::done(Effect::Spawn(Box::new(work)))
    }
}

pub struct Running {
    stop: Arc<AtomicBool>,
    pub thread: Option<JoinHandle<()>>,
    chat: Sender<(u64, String)>,
    screen: Sender<(u64, Option<ScreenOptions>)>,
    camera: Sender<(u64, Option<Option<String>>)>,
    devices: Sender<u64>,
    audio: Sender<(u64, AudioControl)>,
    share_profile: Sender<(u64, ShareProfile, u32)>,
    extras: Sender<(u64, ExtraControl)>,
    view: Arc<Mutex<SessionView>>,
    surface: VideoSurface,
}

impl Running {
    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// (peer, camera): one remote screen or camera. An extra screen's peer is
/// "<peer>EXTRA_SEP<share id>" (extra_key), so the rest of the room code keeps one key type.
pub type TileKey = (String, bool);

/// Never in a socket id (a UUID).
pub const EXTRA_SEP: char = '\u{1f}';

pub fn extra_key(peer: &str, share: &str) -> TileKey {
    (format!("{peer}{EXTRA_SEP}{share}"), false)
}

/// A tile's owner, and its extra screen's id when it is one.
pub fn tile_owner(peer: &str) -> (&str, Option<&str>) {
    peer.split_once(EXTRA_SEP).map_or((peer, None), |(owner, share)| (owner, Some(share)))
}

/// What the room calls a share: ours from the dock's list, a peer's from its screen-shares.
pub fn share_label<'a>(app: &'a App, owner: &str, share: &str) -> Option<&'a str> {
    if Some(owner) == app.view.local_socket_id.as_deref() {
        app.shares.iter().find(|s| s.id == share).map(|s| s.label.as_str())
    } else {
        app.view.remote_shares.get(owner)?.iter().find(|s| s.stream_id == share).map(|s| s.label.as_str())
    }
}

/// The newest frame of one video, handed to its surface (ui::video).
#[derive(Default)]
pub struct Tile {
    pub surface: rune::NativeSurface,
    /// The video on a machine without a hardware GPU (ui::video::software_gpu).
    pub pixels: rune::Pixels,
    pub has_frame: bool,
    pub version: u64,
    /// When the first frame arrived: it fades in over the tile.
    pub shown_at: Option<Instant>,
    /// The video stopped: its last frame fades out in its slot before the tile goes.
    pub leaving_since: Option<Instant>,
}

/// A shared window closed by itself (a game restarting): for FOLLOW_FOR a window of the same
/// executable may take its place, only when the person says so; it could be a launcher or a splash.
pub struct Follow {
    exe: String,
    since: Instant,
    pub found: Option<desktop_native::sources::Source>,
}

const FOLLOW_FOR: Duration = Duration::from_secs(30);

/// What a notice reports, which colours its pill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Info,
    Done,
    Warn,
    Error,
}

#[derive(Default)]
pub struct App {
    pub room: TextEdit,
    /// Recent and favorite rooms (rooms.json).
    pub rooms: Vec<startup::RecentRoom>,
    /// The source and audio choice of the last share, this run only: window ids change between runs.
    pub last_share: Option<(desktop_native::sources::Source, bool)>,
    pub name: TextEdit,
    pub draft: TextEdit,
    pub running: Option<Running>,
    pub view: SessionView,
    pub wizard: Option<Wizard>,
    /// Newest frame per video, ours included, like the web screen tiles.
    pub tiles: HashMap<TileKey, Tile>,
    /// The stage's videos in the order they appeared, the leaving ones still in their slot.
    pub video_order: Vec<TileKey>,
    /// When each peer started or stopped speaking, for the ring to ease between the two.
    pub speaking_since: HashMap<String, (bool, Instant)>,
    /// When the open popover (share menu or device list), the participant menu or a modal opened.
    pub popover_at: Option<Instant>,
    pub menu_opened: Option<Instant>,
    pub modal_at: Option<Instant>,
    /// When the chat or the rail was last hidden or shown, for their slide.
    pub chat_toggled: Option<Instant>,
    pub rail_toggled: Option<Instant>,
    /// When the room screen appeared, for its fade in.
    pub entered: Option<Instant>,
    /// Sharing, camera and microphone as the dock last showed them, and when each changed: the new icon pops in.
    pub dock_icons: [(bool, Option<Instant>); 3],
    /// The video shown alone (web focus mode); the others go to the rail.
    pub focused: Option<TileKey>,
    sent: u64,
    pub mic_device: Option<String>,
    pub output_device: Option<String>,
    /// A device picked while that audio was on: turn it off, then back on with the new device.
    mic_restart: bool,
    output_restart: bool,
    /// The room sound was muted in this room; every room starts with it on (the web does the same).
    output_muted: bool,
    /// When the last audio command went out, for audio_busy.
    audio_sent: Option<Instant>,
    /// Room tones on (saved like the web screenshare.roomSounds), the last one heard and when.
    pub room_sounds: bool,
    /// "Enviar estatísticas de uso anônimas" (desktop_native::metrics), saved in audio.json.
    pub metrics_on: bool,
    pub share_border: bool,
    /// Usage metrics: when our share began, whether the stop button ended it, when the socket id
    /// was lost (a reconnection when it comes back), and whether this room's size was sent.
    share_started_at: Option<Instant>,
    stop_requested: bool,
    lost_at: Option<Instant>,
    /// The executable of the window being shared, read when it started: the process is gone once it closes.
    shared_exe: Option<String>,
    pub follow: Option<Follow>,
    room_reported: bool,
    /// feature_used already sent in this room: once per feature.
    features_used: HashSet<&'static str>,
    heard_sound: u64,
    sound_at: Option<Instant>,
    /// The session generation the saved sound preference was applied to.
    output_generation: u64,
    devices_requested: bool,
    /// Toast like the web ui-notice: the text and when it appeared; it hides after 6 s.
    pub notice: Option<(String, Instant, Tone)>,
    /// The open "Algo deu errado?" form and its text.
    pub feedback: Option<TextEdit>,
    /// The ready reason picked in the feedback sheet (ui::feedback::REASONS).
    pub feedback_reason: Option<usize>,
    /// The join screen shows the profile (the name) instead of the greeting.
    pub editing_profile: bool,
    /// "Por que está travando?": what each screen tile shows (desktop_native::quality).
    pub quality: Quality,
    /// Errors already toasted, so the same ones do not come back every tick.
    shown_errors: String,
    /// Joined at least once: losing the socket id after that means reconnecting.
    pub joined: bool,
    /// Kept across rooms and runs (share-profile.json), like the web localStorage.
    pub profile: ShareProfile,
    pub share_menu: Option<ui::profile::Menu>,
    pub device_picker: Option<ui::dock::Picker>,
    /// The wizard's "Ajustes avançados" is open.
    pub advanced: bool,
    /// Height of the running share, for live bitrate changes.
    share_height: u32,
    /// A new source picked while sharing: started once the old share ends.
    pending_share: Option<ScreenOptions>,
    /// What we share now, the main one ("screen") first; up to shares::MAX.
    pub shares: Vec<LiveShare>,
    /// The audio each share was last told to send, in that session generation.
    sound_sent: (u64, HashMap<String, (bool, bool)>),
    /// The last send-screen-shares, in that generation.
    announced: Option<(u64, Vec<ScreenShareInfo>)>,
    /// The share last started, so it can start again after a reconnection.
    share_options: Option<ScreenOptions>,
    /// Share, camera and microphone as they were in `media_generation`, turned back on in the next one.
    media_before: (Option<ScreenOptions>, bool, bool),
    media_generation: u64,
    pub autostart: bool,
    /// Without a tray (Explorer not running) closing the window quits.
    pub has_tray: bool,
    pub camera_device: Option<String>,
    /// A camera picked while on: started again once the old one has ended.
    camera_restart: bool,
    /// Last cursor position in the window, where the participant menu opens (like the web contextmenu).
    pub cursor: (f32, f32),
    /// When the cursor last moved: fullscreen and the floating window show their name and controls only after that.
    pub cursor_moved: Option<Instant>,
    pub menu_at: Option<(f32, f32)>,
    /// The camera stepped out for a new share and returns once the share is up.
    camera_after_share: bool,
    pub peer_options: Option<(String, Option<bool>)>,
    /// Voice volume by name, kept across runs like the web's screenshare.volume.user.<name>.
    pub voice_volumes: HashMap<String, u8>,
    /// Shared screen audio volume by peer, this session only (the web's screenVolumes).
    pub screen_volumes: HashMap<String, u8>,
    /// What "Reativar" goes back to.
    volume_before_mute: HashMap<(String, bool), u8>,
    /// The volumes the engine has, per (peer, screen); reset on each new connection.
    sent_volumes: HashMap<(String, bool), u8>,
    volumes_generation: u64,
    /// "Silenciar áudio para você" and "Ocultar vídeo para você": this client only, this session only.
    pub hidden_videos: HashSet<TileKey>,
    pub fullscreen: Option<TileKey>,
    /// The video the window floats with, small and on top (ui::room::floating).
    pub floating: Option<TileKey>,
    pub chat_hidden: bool,
    pub rail_hidden: bool,
    /// "Há uma mensagem não enviada…" is open.
    pub confirm_leave: bool,
    /// The camera or microphone failed: the help dialog, with its text.
    pub permission: Option<(ui::permission::Media, &'static str)>,
    /// The last audio request turned the microphone on, so an audio error is the microphone's.
    pub mic_attempt: bool,
    /// Errors already turned into the dialog, so each opens it once.
    seen_camera_error: Option<String>,
    seen_audio_error: Option<String>,
    /// The window is the tray panel (Tauri's compact mode), not the room.
    pub compact: bool,
    /// Shown, as far as the tray toggle is concerned.
    pub visible: bool,
    panel_shown: Option<Instant>,
    panel_blurred: Option<Instant>,
    /// A release newer than this build, and whether its setup is downloading.
    pub update: Option<updater::Release>,
    pub updating: bool,
    /// Started without a click (outside a room): a failure does not open the browser.
    auto_update: bool,
    /// The window's size in points, from the root's layout (iced's responsive).
    pub size: (f32, f32),
    /// When each timer last ran (the iced subscriptions).
    pub timers: Timers,
}

#[derive(Default)]
pub struct Timers {
    pub tick: Option<Instant>,
    pub tray: Option<Instant>,
    pub update: Option<Instant>,
    pub follow: Option<Instant>,
    pub sources: Option<Instant>,
    pub frames: Option<Instant>,
}

pub const NAME_INPUT: &str = "name-input";

/// The first state: what iced's boot read from disk. Side effects (tray, link protocol, the first
/// update check) run in main.rs, never in a headless run.
pub fn boot() -> App {
    let last = startup::last_room();
    let prefs = startup::audio_prefs();
    App {
        visible: !startup::launched_at_login(),
        name: TextEdit::new(if last.name.trim().is_empty() { whoami() } else { last.name }),
        room: TextEdit::new(last.room),
        rooms: startup::recent_rooms(),
        profile: ui::profile::load(),
        autostart: startup::autostart_enabled(),
        room_sounds: !prefs.room_sounds_off,
        metrics_on: !prefs.usage_metrics_off,
        share_border: prefs.share_border,
        voice_volumes: startup::voice_volumes(),
        output_device: prefs.output_device,
        size: (1280.0, 780.0),
        ..Default::default()
    }
}

/// What iced's boot did besides reading the state: the link protocol, a link or autostart rejoin,
/// the first update check, and the window for a login launch with nothing to rejoin.
pub fn start_up(app: &mut App) -> Task {
    desktop_native::metrics::set_enabled(app.metrics_on);
    set_share_border(app.share_border);
    startup::register_link_protocol();
    let link = startup::link_arg().map(|link| room_code(&link).to_owned()).filter(|code| !code.is_empty());
    if let Some(code) = &link {
        app.room = TextEdit::new(code.clone());
    }
    // Like the desktop web client: with autostart on and a saved room, every launch rejoins it.
    let rejoin = link.is_some() || app.autostart && !app.room.text.trim().is_empty();
    updater::clean_up();
    let first = Task::focus(NAME_INPUT).chain(update(app, Message::CheckUpdate));
    if rejoin {
        first.chain(update(app, Message::Join))
    } else if startup::launched_at_login() {
        // Nothing to rejoin: a tray icon alone would look like the app failed to start.
        first.chain(show_window(app))
    } else {
        first
    }
}

/// Made-up state for headless snapshots and tests: never the user's own name, rooms or devices.
pub fn sample() -> App {
    App {
        visible: true,
        name: TextEdit::new("Ana"),
        room: TextEdit::new("festa-do-cs"),
        rooms: vec![startup::RecentRoom { id: "festa-do-cs".into(), favorite: true, ..Default::default() }, startup::RecentRoom { id: "4f8a2c1e".into(), ..Default::default() }],
        profile: SharePreset::Video.profile(),
        room_sounds: true,
        size: (1280.0, 780.0),
        ..Default::default()
    }
}

/// A room with three people and a short chat, connected to nothing.
pub fn sample_room(app: &mut App) {
    sample_room_with(app, |_| {});
}

/// The sample room with its session view changed by `adjust` (the view is read back from the session).
pub fn sample_room_with(app: &mut App, adjust: impl FnOnce(&mut SessionView)) {
    use desktop_native::session::{ChatMessage, Participant};
    let person = |id: &str, name: &str, muted: bool| Participant { socket_id: id.into(), username: name.into(), is_muted: muted, ..Default::default() };
    let message = |id: Option<&str>, name: &str, text: &str, minute: i64| ChatMessage {
        sender_socket_id: id.map(Into::into),
        username: name.into(),
        content: text.into(),
        timestamp: 1_764_633_600_000 + minute * 60_000,
        ..Default::default()
    };
    let view = SessionView {
        generation: 1,
        local_socket_id: Some("a".into()),
        participants: vec![person("a", "Ana", true), person("b", "Bruno Lima", false), person("c", "Carla", false)],
        messages: [message(Some("b"), "Bruno Lima", "cheguei, já tô no Discord", 0), message(Some("a"), "Ana", "Bora? Vou compartilhar o jogo agora", 1)].into(),
        speaking: ["c".to_owned()].into_iter().collect(),
        output_enabled: true,
        devices_loaded: true,
        audio_outputs: vec![desktop_native::session::AudioDevice { id: "1".into(), label: "Alto-falantes (Realtek)".into() }],
        audio_inputs: vec![desktop_native::session::AudioDevice { id: "m1".into(), label: "Microfone (HyperX Cloud II)".into() }, desktop_native::session::AudioDevice { id: "m2".into(), label: "Microfone (Realtek)".into() }],
        ..Default::default()
    };
    let mut view = view;
    adjust(&mut view);
    let (chat, _) = channel();
    let (screen, _) = channel();
    let (camera, _) = channel();
    let (devices, _) = channel();
    let (audio, _) = channel();
    let (share_profile, _) = channel();
    let (extras, _) = channel();
    let shared = Arc::new(Mutex::new(view.clone()));
    // A session thread that only waits to be stopped, so the dock reads "connected".
    let stop: Arc<AtomicBool> = Arc::default();
    let waiting = stop.clone();
    let thread = std::thread::spawn(move || {
        while !waiting.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    app.running = Some(Running { stop, thread: Some(thread), chat, screen, camera, devices, audio, share_profile, extras, view: shared, surface: VideoSurface::default() });
    app.view = view;
    app.joined = true;
    // Carla has been talking a while: her ring is fully on in a one-frame snapshot.
    app.speaking_since.insert("c".into(), (true, Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now)));
}

/// The sample room with Bruno sharing his screen: a made-up gradient frame on his tile.
pub fn sample_video(app: &mut App) {
    sample_room(app);
    app.view.screen_sharers = ["b".to_owned()].into();
    if let Some(running) = &app.running {
        *running.view.lock().unwrap() = app.view.clone();
    }
    let key = ("b".to_owned(), false);
    let (width, height) = (320u32, 180u32);
    let y = (0..height).flat_map(|row| (0..width).map(move |col| (40 + (col * 120 / width) + (row * 60 / height)) as u8)).collect();
    let chroma = (width / 2 * height / 2) as usize;
    let frame = desktop_native::VideoFrameSnapshot { width, height, y, u: vec![150; chroma], v: vec![110; chroma], peer_id: "b".into(), track_id: "t".into() };
    let tile = app.tiles.entry(key.clone()).or_default();
    tile.has_frame = true;
    ui::video::push(tile, &frame, 1);
    app.video_order = vec![key];
}

/// The wizard over the sample room with made-up sources (never the real screen, Wizard tests rule).
pub fn sample_wizard(app: &mut App) {
    use desktop_native::sources::{Source, SourceKind};
    sample_room(app);
    let source = |id: &str, title: &str, kind: SourceKind| Source { id: id.into(), title: title.into(), hwnd: 0, pid: 1, rect: (0, 0, 1920, 1080), kind };
    let mut wizard = Wizard::open();
    let _ = wizard.set_sources(vec![source("s1", "Tela 1", SourceKind::Screen), source("w1", "Counter-Strike 2", SourceKind::Window), source("w2", "Bloco de Notas", SourceKind::Window)]);
    let thumb = |r: u8, g: u8, b: u8| {
        let pixels = rune::Pixels::new();
        pixels.set(16, 9, [r, g, b, 255].repeat(16 * 9));
        Some(pixels)
    };
    wizard.set_thumbnail("s1".into(), thumb(40, 70, 120));
    wizard.set_thumbnail("w1".into(), thumb(120, 90, 40));
    wizard.set_thumbnail("w2".into(), None);
    wizard.thumbs_at.clear();
    wizard.select("w1");
    app.wizard = Some(wizard);
}

/// Brings the (possibly hidden) window back as the room window, out of the panel's mode, and focuses it.
pub fn show_window(app: &mut App) -> Task {
    app.visible = true;
    let unfloat = if app.compact { Task::none() } else { set_floating(app, None) };
    let was_compact = std::mem::take(&mut app.compact);
    unfloat.chain(Task::window(Win::Show { was_compact }))
}

fn open_panel(app: &mut App, tray: (f64, f64, f64, f64)) -> Task {
    // The panel sizes and lifts the window itself; leaving it restores the room window.
    app.floating = None;
    let windowed = set_fullscreen(app, None);
    let framed = !app.compact;
    app.compact = true;
    app.visible = true;
    app.panel_shown = Some(Instant::now());
    windowed.chain(Task::window(Win::Panel { tray, framed }))
}

fn hide_panel(app: &mut App) -> Task {
    app.visible = false;
    app.panel_blurred = Some(Instant::now());
    Task::window(Win::Hide)
}

/// The tray item a menu pick or a shortcut-free click maps to.
fn tray_action(app: &mut App, action: tray::Action) -> Task {
    match action {
        tray::Action::Open => show_window(app),
        // tray_click_action in the Tauri app.
        tray::Action::Panel(x, y, w, h) => match (app.visible, app.compact) {
            (true, false) => show_window(app),
            (true, true) => hide_panel(app),
            // This click already closed the panel through its blur.
            _ if app.panel_blurred.is_some_and(|at| at.elapsed() < Duration::from_millis(400)) => Task::none(),
            _ => open_panel(app, (x, y, w, h)),
        },
        tray::Action::Mic => update(app, Message::ToggleMic),
        tray::Action::Camera => update(app, Message::ToggleCamera),
        tray::Action::Output => update(app, Message::ToggleOutput),
        tray::Action::Screen if sharing(&app.view) => update(app, Message::StopShare),
        // Forms open in the full window, as in the Tauri app.
        tray::Action::Screen => show_window(app).chain(update(app, Message::OpenWizard)),
        tray::Action::ShareAgain => ui::wizard::load_sources_into(Message::ShareAgain),
        tray::Action::Leave => update(app, Message::Leave),
        tray::Action::Update => update(app, Message::Update),
        tray::Action::Logs => {
            telemetry::open_logs();
            Task::none()
        }
        tray::Action::Feedback => show_window(app).chain(update(app, Message::Feedback(true))),
        tray::Action::Quit => {
            app.running = None;
            Task::exit()
        }
    }
}

/// The update's tray item and join screen link.
pub fn update_label(app: &App) -> Option<String> {
    let release = app.update.as_ref()?;
    Some(match (app.updating, updater::can_install(release)) {
        (true, _) => format!("Baixando a versão {}…", release.label()),
        (false, true) => format!("Atualizar para a versão {}", release.label()),
        (false, false) => format!("Baixar a versão {}", release.label()),
    })
}

pub fn tray_state(app: &App) -> tray::State {
    let view = &app.view;
    let local = view.local_socket_id.as_deref();
    tray::State {
        in_room: app.running.is_some(),
        connected: local.is_some(),
        mic: view.microphone_enabled,
        camera: camera_on(view),
        output_muted: !view.output_enabled,
        sharing: sharing(view),
        shares: app.shares.len(),
        participants: view.participants.len(),
        remote_sharing: view.screen_sharers.iter().chain(&view.camera_sharers).any(|id| Some(id.as_str()) != local),
        // Checked again on click against a fresh listing (Message::ShareAgain).
        share_again: app.last_share.as_ref().filter(|_| local.is_some() && !sharing(view)).map(|(source, _)| source.title.clone()),
        update: update_label(app),
    }
}

/// A room link opened while the app runs: join it, unless we are in another room already.
pub fn open_link(app: &mut App, link: &str) -> Task {
    let code = room_code(link).to_owned();
    if code.is_empty() || app.running.is_some() && code == app.room.text {
        return Task::none();
    }
    if app.running.is_some() {
        app.notice = Some((format!("Saia da sala para entrar em {code}"), Instant::now(), Tone::Warn));
        return Task::none();
    }
    app.room = TextEdit::new(code);
    update(app, Message::Join)
}

/// A pasted room link (…/?roomId=abc) joins that room, as the web join form takes ?roomId=.
pub fn room_code(input: &str) -> &str {
    let code = input.split_once("roomId=").map_or(input, |(_, rest)| rest.split(['&', '#']).next().unwrap_or_default());
    code.trim()
}

fn whoami() -> String {
    std::env::var("USERNAME").unwrap_or_else(|_| "Nativo".into())
}

pub fn update(app: &mut App, message: Message) -> Task {
    // What the user did, in Sentry's breadcrumbs and logs, so an error comes with the steps before it.
    let action = match &message {
        Message::Join => Some("join room"),
        Message::Leave => Some("leave room"),
        Message::StartShare => Some("start share"),
        Message::StopShare => Some("stop share"),
        Message::ToggleCamera => Some("toggle camera"),
        Message::ToggleMic => Some("toggle microphone"),
        Message::ToggleOutput => Some("toggle sound"),
        _ => None,
    };
    if let Some(action) = action {
        telemetry::breadcrumb("ui", action);
        telemetry::info(action);
    }
    match message {
        Message::PrivateRoom => {
            app.room = TextEdit::new(format!("{:032x}", rand::random::<u128>()));
            return update(app, Message::Join);
        }
        Message::NewRoom => {
            app.room = TextEdit::new("");
            return update(app, Message::Join);
        }
        Message::EditProfile(open) => {
            app.editing_profile = open && !app.rooms.is_empty();
            if open {
                return Task::focus(NAME_INPUT);
            }
        }
        Message::PickRoom(id) => {
            app.room = TextEdit::new(id);
            feature_used(app, "recent_room");
            return update(app, Message::Join);
        }
        Message::ToggleFavoriteRoom(id) => {
            app.rooms = startup::toggle_favorite(&app.rooms, &id);
            startup::save_recent_rooms(&app.rooms);
        }
        // The app restarts when the download ends: a room opened meanwhile would drop.
        Message::Join if app.auto_update && app.updating => app.notice = Some(("Atualizando o app; tente entrar em alguns segundos.".into(), Instant::now(), Tone::Info)),
        Message::Join if app.running.is_none() && !app.name.text.trim().is_empty() => {
            // Empty code creates a room, like the web join form.
            let room = match room_code(&app.room.text) {
                "" => format!("{:08x}", rand::random::<u32>()),
                code => code.into(),
            };
            app.room = TextEdit::new(room.clone());
            startup::save_last_room(app.name.text.trim(), &room);
            app.rooms = startup::remember_room(&app.rooms, &room);
            startup::save_recent_rooms(&app.rooms);
            app.running = Some(start(room, app.name.text.trim().into()));
            app.entered = Some(Instant::now());
            return Task::focus(room::CHAT_INPUT);
        }
        Message::Join => {}
        Message::Leave if !app.draft.text.trim().is_empty() && !app.confirm_leave => {
            app.confirm_leave = true;
            app.modal_at = Some(Instant::now());
            // The tray's "Sair da sala" may come with the window hidden; unfocusing keeps Enter off the chat.
            return set_fullscreen(app, None).chain(show_window(app)).chain(Task::focus("leave-confirm"));
        }
        Message::PermissionRetry => match app.permission.take() {
            Some((ui::permission::Media::Camera, _)) => return update(app, Message::ToggleCamera),
            Some((ui::permission::Media::Microphone, _)) => audio(app, AudioControl::Microphone { enabled: true, device_id: app.mic_device.clone() }),
            None => {}
        },
        Message::PermissionSettings => {
            if let Some((media, _)) = app.permission {
                ui::permission::open_settings(media);
            }
        }
        Message::PermissionClose => app.permission = None,
        Message::CancelLeave => {
            app.confirm_leave = false;
            return Task::focus(room::CHAT_INPUT);
        }
        Message::Leave => {
            // Leaving turns the rejoin off, as in the web client: the next launch must not return here.
            if app.autostart {
                if let Err(error) = startup::set_autostart(false) {
                    app.notice = Some((error, Instant::now(), Tone::Error));
                }
            }
            if let Some(at) = app.share_started_at.take() {
                share_ended(app, at, "left");
            }
            if let Some(at) = app.entered {
                desktop_native::metrics::send("room_left", &[("minutes", desktop_native::metrics::minutes_bucket(at.elapsed()).into())]);
            }
            // Dropping Running joins the session thread: the engine stops the share and closes peers.
            let windowed = set_floating(app, None);
            let App { name, room, rooms, last_share, mic_device, output_device, room_sounds, metrics_on, share_border, camera_device, profile, advanced, has_tray, notice, chat_hidden, rail_hidden, compact, visible, voice_volumes, update, updating, size, timers, .. } = std::mem::take(app);
            *app = App { name, room, rooms, last_share, mic_device, output_device, room_sounds, metrics_on, share_border, camera_device, profile, advanced, has_tray, notice, chat_hidden, rail_hidden, compact, visible, voice_volumes, update, updating, size, timers, ..Default::default() };
            tray::update(tray_state(app));
            return windowed.chain(Task::focus(NAME_INPUT));
        }
        Message::ToggleAutostart(enabled) => match startup::set_autostart(enabled) {
            Ok(()) => app.autostart = enabled,
            Err(error) => app.notice = Some((error, Instant::now(), Tone::Error)),
        },
        Message::CheckUpdate => return Task::perform(updater::check(), Message::UpdateFound),
        Message::UpdateFound(Some(release)) => {
            if app.update.as_ref().map(|known| known.version) != Some(release.version) {
                // Few people clicked the tray item (1.0.2 kept most installs for weeks). Idle in the tray
                // or just started with Windows, update; a window someone just opened is left alone.
                let idle = !app.visible || startup::launched_at_login();
                let auto = idle && app.running.is_none() && !app.updating && updater::can_install(&release);
                let text = if auto { format!("Atualizando para a versão {}…", release.label()) } else { format!("Nova versão {} disponível no menu da bandeja", release.label()) };
                app.notice = Some((text, Instant::now(), Tone::Info));
                app.update = Some(release);
                if auto {
                    app.auto_update = true;
                    return update(app, Message::Update);
                }
            }
        }
        Message::UpdateFound(None) => {}
        Message::Update => {
            let Some(release) = app.update.clone().filter(|_| !app.updating) else { return Task::none() };
            if !updater::can_install(&release) {
                updater::open_page(&release);
                return Task::none();
            }
            app.updating = true;
            telemetry::info(&format!("update: installing {}", release.label()));
            return Task::perform(updater::install(release), Message::UpdateStarted);
        }
        Message::UpdateStarted(Ok(())) => {
            app.running = None;
            return Task::exit();
        }
        Message::UpdateStarted(Err(error)) => {
            app.updating = false;
            telemetry::warn(&format!("update failed: {error}"));
            app.notice = Some(("Não foi possível atualizar agora. Tente de novo pelo menu da bandeja.".into(), Instant::now(), Tone::Error));
            // The page still has the setup to run by hand; the tray item stays for a retry.
            if let Some(release) = app.update.as_ref().filter(|_| !std::mem::take(&mut app.auto_update)) {
                updater::open_page(release);
            }
        }
        Message::TrayPoll => {
            let mut tasks: Vec<_> = tray::actions().into_iter().map(|action| tray_action(app, action)).collect();
            if startup::show_requested() {
                tasks.push(show_window(app));
                if let Some(link) = startup::take_link() {
                    tasks.push(open_link(app, &link));
                }
            }
            tray::update(tray_state(app));
            return Task::batch(tasks);
        }
        Message::Send => {
            if let Some(running) = &app.running {
                if app.view.local_socket_id.is_none() {
                    // A reconnect drops queued messages: keep the text for when the room is back.
                    app.notice = Some(("Sem conexão com a sala. A mensagem fica no campo até reconectar.".into(), Instant::now(), Tone::Warn));
                } else if !app.draft.text.trim().is_empty() {
                    let text = app.draft.text.clone();
                    app.draft.clear();
                    let _ = running.chat.send((app.view.generation, text));
                }
            }
        }
        Message::ToggleCamera => {
            if let Some(running) = &app.running {
                let start = !camera_on(&app.view);
                let _ = running.camera.send((app.view.generation, start.then(|| app.camera_device.clone())));
            }
        }
        Message::CameraDevice(id) => {
            app.device_picker = None;
            app.camera_device = id;
            // Like the microphone: a camera picked while on restarts with it.
            if let (Some(running), true) = (&app.running, camera_on(&app.view)) {
                let _ = running.camera.send((app.view.generation, None));
                app.camera_restart = true;
            }
        }
        Message::ToggleMic => audio(app, AudioControl::Microphone { enabled: !app.view.microphone_enabled, device_id: app.mic_device.clone() }),
        // A click before the last command lands would read a stale state and undo it.
        Message::ToggleOutput if audio_busy(app.audio_sent.map(|at| at.elapsed()), app.view.audio_pending) => {}
        Message::ToggleOutput => {
            app.output_muted = app.view.output_enabled;
            audio(app, AudioControl::Output { enabled: !app.view.output_enabled, device_id: app.output_device.clone() });
        }
        Message::MicDevice(id) => {
            app.device_picker = None;
            app.mic_device = id;
            if app.view.microphone_enabled {
                app.mic_restart = true;
                audio(app, AudioControl::Microphone { enabled: false, device_id: None });
            }
        }
        Message::OutputDevice(id) => {
            app.device_picker = None;
            app.output_device = id;
            save_audio(app);
            if app.view.output_enabled {
                app.output_restart = true;
                audio(app, AudioControl::Output { enabled: false, device_id: None });
            }
        }
        Message::OpenWizard => {
            app.share_menu = None;
            let mut wizard = Wizard::open();
            // The last source comes back selected, so Enter shares it again; a closed window drops out
            // with the first listing (Wizard::set_sources).
            if let Some((source, audio)) = &app.last_share {
                wizard.selected = Some(source.clone());
                wizard.audio = *audio;
            }
            app.wizard = Some(wizard);
            app.modal_at = Some(Instant::now());
            // Focusing an id nobody has unfocuses the chat behind the modal, so A, P and Enter reach the wizard.
            return Task::batch([ui::wizard::load_sources(), Task::focus("share-wizard")]);
        }
        Message::AddShare => {
            if can_add_share(app).is_err() {
                return Task::none();
            }
            app.share_menu = None;
            let mut wizard = Wizard::open();
            wizard.adding = true;
            wizard.busy = app.shares.iter().map(|share| share.source.clone()).collect();
            app.wizard = Some(wizard);
            app.modal_at = Some(Instant::now());
            return Task::batch([ui::wizard::load_sources(), Task::focus("share-wizard")]);
        }
        Message::StopExtra(id) => {
            app.shares.retain(|share| share.id != id);
            if let Some(running) = &app.running {
                let _ = running.extras.send((app.view.generation, ExtraControl::Stop(id)));
            }
        }
        Message::ToggleShareSound(id) => {
            if let Some(share) = app.shares.iter_mut().find(|share| share.id == id) {
                share.wants = !share.wants;
            }
        }
        Message::CloseWizard => {
            app.wizard = None;
            return Task::focus(room::CHAT_INPUT);
        }
        Message::Sources(sources) => {
            if let Some(wizard) = &mut app.wizard {
                return ui::wizard::load_thumbnails(&wizard.set_sources(sources));
            }
        }
        Message::RefreshSources(force) => {
            if let Some(wizard) = &mut app.wizard {
                if force {
                    // The listing in flight, if any, reloads every thumbnail when it lands.
                    wizard.thumbs.clear();
                }
                if !wizard.loading {
                    wizard.loading = true;
                    return ui::wizard::load_sources();
                }
            }
        }
        Message::Thumbnail(id, handle) => {
            if let Some(wizard) = &mut app.wizard {
                wizard.set_thumbnail(id, handle);
            }
        }
        Message::Pick(id) => {
            if let Some(wizard) = &mut app.wizard {
                wizard.select(&id);
            }
        }
        Message::ToggleShareAudio => {
            if let Some(wizard) = &mut app.wizard {
                wizard.audio = !wizard.audio;
            }
        }
        Message::SetProfile(profile) => {
            if let Some(wizard) = &mut app.wizard {
                wizard.list = None;
            }
            app.profile = profile;
            ui::profile::save(profile);
            if let (Some(running), "active") = (&app.running, app.view.screen_state.as_str()) {
                let _ = running.share_profile.send((app.view.generation, profile, app.share_height));
            }
        }
        // One popover at a time, like the web <details> pickers.
        Message::ShareMenu(page) => {
            // A page change inside the open menu does not rise again.
            if app.share_menu.is_none() {
                app.popover_at = Some(Instant::now());
            }
            app.share_menu = page;
            app.device_picker = None;
        }
        Message::DevicePicker(picker) => {
            if picker.is_some() && picker != app.device_picker {
                app.popover_at = Some(Instant::now());
            }
            app.device_picker = picker;
            app.share_menu = None;
        }
        Message::ToggleAdvanced => app.advanced = !app.advanced,
        Message::WizardTab(kind) => {
            if let Some(wizard) = &mut app.wizard {
                wizard.tab = Some(kind);
            }
        }
        Message::WizardList(list) => {
            if let Some(wizard) = &mut app.wizard {
                wizard.list = list;
            }
        }
        Message::ToggleRoomSounds => {
            app.room_sounds = !app.room_sounds;
            save_audio(app);
        }
        Message::ToggleShareBorder => {
            app.share_border = !app.share_border;
            set_share_border(app.share_border);
            save_audio(app);
        }
        Message::ToggleMetrics => {
            app.metrics_on = !app.metrics_on;
            desktop_native::metrics::set_enabled(app.metrics_on);
            save_audio(app);
        }
        Message::PeerOptions(target) => {
            app.menu_at = target.is_some().then_some(app.cursor);
            app.menu_opened = target.is_some().then(Instant::now);
            app.peer_options = target;
        }
        Message::Cursor(position) => {
            app.cursor = position;
            app.cursor_moved = Some(Instant::now());
        }
        Message::Explain(text) => app.notice = Some((text, Instant::now(), Tone::Info)),
        Message::FeedbackReason(i) => app.feedback_reason = (app.feedback_reason != Some(i)).then_some(i),
        Message::Feedback(open) => {
            let opening = app.feedback.is_none() && open;
            if opening || !open {
                app.feedback_reason = None;
            }
            app.feedback = open.then(|| app.feedback.take().unwrap_or_default());
            if opening {
                return Task::focus(ui::feedback::INPUT);
            }
        }
        Message::SendFeedback => {
            let typed = app.feedback.as_ref().map(|draft| draft.text.trim().to_owned()).unwrap_or_default();
            let reason = app.feedback_reason.and_then(|i| ui::feedback::REASONS.get(i));
            let text = match (reason, typed.is_empty()) {
                (None, true) => return Task::focus(ui::feedback::INPUT),
                (None, false) => typed,
                (Some(reason), true) => (*reason).to_owned(),
                (Some(reason), false) => format!("{reason}: {typed}"),
            };
            app.feedback = None;
            app.feedback_reason = None;
            let sent = telemetry::send_feedback(&text);
            app.notice = Some((if sent { "Obrigado! Recebemos seu relato." } else { "Esta versão não envia relatos. Use a pasta de logs." }.into(), Instant::now(), if sent { Tone::Done } else { Tone::Warn }));
        }
        Message::TogglePeerMute(peer, screen) => {
            let current = volume(app, &peer, screen);
            let next = if current > 0 {
                app.volume_before_mute.insert((peer.clone(), screen), current);
                0
            } else {
                app.volume_before_mute.remove(&(peer.clone(), screen)).filter(|v| *v > 0).unwrap_or(100)
            };
            return update(app, Message::Volume(peer, screen, next));
        }
        Message::Volume(peer, screen, percent) => {
            if screen {
                app.screen_volumes.insert(peer.clone(), percent);
            } else if let Some(name) = app.view.participants.iter().find(|p| p.socket_id == peer).map(|p| p.username.clone()) {
                app.voice_volumes.insert(name, percent);
                startup::save_voice_volumes(&app.voice_volumes);
            }
            send_volume(app, peer, screen, percent);
        }
        Message::ToggleHideVideo(key) => {
            if !app.hidden_videos.insert(key.clone()) {
                app.hidden_videos.remove(&key);
            }
        }
        Message::StartShare if app.wizard.as_ref().is_some_and(|wizard| wizard.adding) => {
            let wizard = app.wizard.take().unwrap();
            let (Some(running), Some(options), Some(source), Some(id)) = (&app.running, wizard.options(app.profile), wizard.selected.clone(), shares::next_id(&app.shares)) else {
                return Task::focus(room::CHAT_INPUT);
            };
            let label = shares::label(&source, &desktop_native::sources::exe_names(), &app.shares);
            app.shares.push(LiveShare { id: id.into(), source, has_audio: wizard.audio, wants: true, label, started: Instant::now(), seen: false });
            let _ = running.extras.send((app.view.generation, ExtraControl::Start(id.into(), options)));
            feature_used(app, "extra_share");
            return Task::focus(room::CHAT_INPUT);
        }
        Message::StartShare => {
            if let (Some(running), Some(options)) = (&app.running, app.wizard.as_ref().and_then(|w| w.options(app.profile))) {
                app.share_height = options.height;
                app.last_share = app.wizard.as_ref().and_then(|wizard| Some((wizard.selected.clone()?, wizard.audio)));
                if let Some((source, audio)) = app.last_share.clone() {
                    // The main share is first; a swap keeps the extras.
                    app.shares.retain(|share| share.id != "screen");
                    let label = shares::label(&source, &desktop_native::sources::exe_names(), &app.shares);
                    app.shares.insert(0, LiveShare { id: "screen".into(), source, has_audio: audio, wants: true, label, started: Instant::now(), seen: false });
                }
                if sharing(&app.view) {
                    // "Trocar tela ou janela": the engine takes one share at a time, so stop first
                    // and start the new source once it has ended (tick).
                    // shortcut: viewers see the share stop and start; swap the track in place if that bothers.
                    let _ = running.screen.send((app.view.generation, None));
                    app.pending_share = Some(options);
                } else {
                    // Receivers take a peer's first video track as the screen only while it shares no
                    // camera (PeerConnections.onTrack), so the camera steps out and returns after it.
                    // shortcut: viewers see the camera blink; the web recreates the peer connections instead.
                    if camera_on(&app.view) {
                        let _ = running.camera.send((app.view.generation, None));
                        app.camera_after_share = true;
                    }
                    app.share_options = Some(options.clone());
                    let _ = running.screen.send((app.view.generation, Some(options)));
                }
                app.wizard = None;
                return Task::focus(room::CHAT_INPUT);
            }
        }
        Message::ShareAgain(sources) => {
            let Some((last, audio)) = app.last_share.clone() else { return Task::none() };
            if app.running.is_none() || app.view.local_socket_id.is_none() || sharing(&app.view) {
                return Task::none();
            }
            // Only that same window (id, process and title) still open: never a guess at what goes out.
            let Some(source) = sources.into_iter().find(|s| s.id == last.id && s.pid == last.pid && s.title == last.title) else {
                app.notice = Some(("A janela de antes não está mais aberta. Escolha o que compartilhar.".into(), Instant::now(), Tone::Warn));
                return show_window(app).chain(update(app, Message::OpenWizard));
            };
            app.notice = Some((format!("Compartilhando de novo: {}", source.title), Instant::now(), Tone::Done));
            feature_used(app, "share_again");
            let mut wizard = Wizard::open();
            wizard.selected = Some(source);
            wizard.audio = audio;
            app.wizard = Some(wizard);
            return update(app, Message::StartShare);
        }
        Message::FollowPoll => {
            let Some(follow) = &app.follow else { return Task::none() };
            if follow.since.elapsed() >= FOLLOW_FOR {
                app.follow = None;
            } else if follow.found.is_none() {
                return ui::wizard::load_sources_into(Message::FollowSources);
            }
        }
        Message::FollowSources(sources) => {
            if sharing(&app.view) || app.view.local_socket_id.is_none() {
                app.follow = None;
            }
            let Some(follow) = app.follow.as_mut().filter(|follow| follow.found.is_none()) else { return Task::none() };
            if let Some(source) = desktop_native::sources::reopened(sources, &desktop_native::sources::exe_names(), &follow.exe) {
                // The tray's "Compartilhar de novo" now names it too: the app is often hidden mid-game.
                let audio = app.last_share.as_ref().is_some_and(|(_, audio)| *audio);
                app.last_share = Some((source.clone(), audio));
                follow.found = Some(source);
                follow.since = Instant::now();
            }
        }
        Message::FollowAccept => {
            app.follow = None;
            feature_used(app, "follow_window");
            return ui::wizard::load_sources_into(Message::ShareAgain);
        }
        Message::FollowDismiss => app.follow = None,
        Message::StopShare => {
            app.stop_requested = true;
            if let Some(running) = &app.running {
                let _ = running.screen.send((app.view.generation, None));
            }
            stop_extras(app);
        }
        Message::Tick => {
            let task = tick(app);
            sync_shares(app);
            usage_metrics(app);
            return task;
        }
        Message::Focus(key) => app.focused = (app.focused.as_ref() != Some(&key)).then_some(key),
        Message::Fullscreen(key) => return set_fullscreen(app, key),
        Message::Float(key) => {
            if key.is_some() {
                feature_used(app, "floating");
            }
            return set_floating(app, key);
        }
        Message::ToggleChat => {
            app.chat_hidden = !app.chat_hidden;
            app.chat_toggled = Some(Instant::now());
        }
        Message::ToggleRail => {
            app.rail_hidden = !app.rail_hidden;
            app.rail_toggled = Some(Instant::now());
        }
        Message::Tray(action) => return tray_action(app, action),
        // hide_panel_on_blur: not while it is still opening.
        Message::PanelBlur if app.compact && app.visible && app.panel_shown.is_some_and(|at| at.elapsed() >= Duration::from_millis(250)) => {
            return hide_panel(app);
        }
        Message::PanelBlur => {}
        Message::PanelOptions => {
            let next = if sharing(&app.view) { Message::ShareMenu(Some(ui::profile::Menu::Main)) } else { Message::OpenWizard };
            return show_window(app).chain(update(app, next));
        }
        Message::ViewTile(key) => {
            app.focused = Some(key);
            return show_window(app);
        }
        Message::CopyRoom => {
            // The one link for the web and the app (the web's Abrir no app hands it over).
            app.notice = Some(("Link da sala copiado".into(), Instant::now(), Tone::Done));
            return Task::done(Effect::Copy(format!("https://screen-share.fly.dev/?roomId={}", app.room.text)));
        }
        // Closing keeps the app in the tray, in the room, like the Tauri app; "Encerrar app" quits.
        Message::CloseRequested if app.has_tray => {
            app.visible = false;
            return Task::window(Win::Hide);
        }
        Message::CloseRequested => {
            app.running = None;
            return Task::exit();
        }
    }
    Task::none()
}

/// Keys no focused control took: dock shortcuts and the wizard without a mouse. None: not ours
/// (Tab moves the focus in Rune itself).
pub fn shortcut(app: &mut App, event: &KeyEvent) -> Option<Task> {
    let message = match (&event.key, &mut app.wizard) {
        (_, _) if app.running.is_none() => return None,
        (Key::Escape, _) if app.feedback.is_some() => Message::Feedback(false),
        (Key::Escape, _) if app.confirm_leave => Message::CancelLeave,
        (Key::Escape, _) if app.permission.is_some() => Message::PermissionClose,
        (Key::Enter, _) if app.permission.is_some() => Message::PermissionRetry,
        (Key::Enter, _) if app.confirm_leave => Message::Leave,
        (Key::Escape, Some(_)) => Message::CloseWizard,
        (Key::Escape, None) if app.peer_options.is_some() => Message::PeerOptions(None),
        (Key::Escape, None) if app.fullscreen.is_some() => Message::Fullscreen(None),
        (Key::Escape, None) if app.floating.is_some() => Message::Float(None),
        (Key::Escape, None) if app.device_picker.is_some() => Message::DevicePicker(None),
        // Like the web menu: Esc leaves a field's options first, then closes the menu.
        (Key::Escape, None) if app.share_menu.is_some() => Message::ShareMenu((app.share_menu != Some(ui::profile::Menu::Main)).then_some(ui::profile::Menu::Main)),
        (Key::Right | Key::Down, Some(wizard)) => {
            wizard.step(1);
            return Some(Task::none());
        }
        (Key::Left | Key::Up, Some(wizard)) => {
            wizard.step(-1);
            return Some(Task::none());
        }
        (Key::Text(text), Some(_)) if text.eq_ignore_ascii_case("a") => Message::ToggleShareAudio,
        (Key::Text(text), Some(_)) if text.eq_ignore_ascii_case("p") => {
            let next = ui::profile::matching(app.profile).and_then(|p| SharePreset::ALL.iter().position(|q| *q == p)).map_or(0, |i| i + 1);
            Message::SetProfile(SharePreset::ALL[next % SharePreset::ALL.len()].profile())
        }
        (Key::Enter, Some(_)) => Message::StartShare,
        (Key::Function(2), _) => Message::ToggleMic,
        (Key::Function(3), _) => Message::ToggleOutput,
        (Key::Function(6), _) => Message::ToggleCamera,
        (Key::Function(4), None) if sharing(&app.view) => Message::StopShare,
        (Key::Function(4), None) => Message::OpenWizard,
        (Key::Function(5), None) => Message::ShareMenu(app.share_menu.is_none().then_some(ui::profile::Menu::Main)),
        _ => return None,
    };
    Some(update(app, message))
}

/// The local camera is on or starting.
pub fn camera_on(view: &SessionView) -> bool {
    matches!(view.camera_state.as_str(), "pending" | "active")
}

/// The local share is on or starting.
/// "Adicionar tela ou janela", or why not.
pub fn can_add_share(app: &App) -> Result<(), &'static str> {
    if !app.view.multi_screen {
        Err("Este servidor ainda não aceita várias telas por pessoa.")
    } else if shares::next_id(&app.shares).is_none() {
        Err("Limite de 3 telas ou janelas ao mesmo tempo.")
    } else if app.view.screen_state != "active" {
        Err("Espere a primeira tela começar.")
    } else {
        Ok(())
    }
}

/// Stops every extra share; the main one goes through `screen`.
fn stop_extras(app: &mut App) {
    let extras: Vec<String> = app.shares.iter().filter(|share| share.id != "screen").map(|share| share.id.clone()).collect();
    app.shares.clear();
    if let Some(running) = &app.running {
        for id in extras {
            let _ = running.extras.send((app.view.generation, ExtraControl::Stop(id)));
        }
    }
}

/// Every tick: the dock's list follows the engine, each share's sound follows the rule
/// (shares::effective_audio), and the room hears of the list (send-screen-shares).
fn sync_shares(app: &mut App) {
    let view = &app.view;
    let grace = Duration::from_secs(3);
    let pending = app.pending_share.is_some();
    let present = |share: &LiveShare| if share.id == "screen" { sharing(view) || pending } else { view.extra_states.contains_key(&share.id) };
    for share in &mut app.shares {
        share.seen |= present(share);
    }
    // Gone from the engine (ended, refused, or a reconnection), after a moment to get there.
    app.shares.retain(|share| present(share) || (!share.seen && share.started.elapsed() < grace));
    // shortcut: the main share ending ends the extras too; promoting an extra to main would keep
    // them for old clients, which see only "screen". After a reconnection only the main returns.
    if !app.shares.iter().any(|share| share.id == "screen") && !app.shares.is_empty() {
        stop_extras(app);
    }
    let view = &app.view;
    let active = |share: &LiveShare| if share.id == "screen" { view.screen_state == "active" } else { view.extra_states.get(&share.id).is_some_and(|state| state == "active") };
    let Some(running) = &app.running else { return };
    if app.sound_sent.0 != view.generation {
        app.sound_sent = (view.generation, HashMap::new());
    }
    let effective = shares::effective_audio(&app.shares);
    // The main held only because another share covers it keeps its sound for old clients,
    // which get the main screen alone.
    let wanted: Vec<((bool, bool), &LiveShare)> = app.shares.iter().zip(effective).map(|(share, send)| ((send, !send && share.wants && share.id == "screen"), share)).collect();
    let mut changes: Vec<(String, (bool, bool))> = wanted.into_iter().filter(|(audio, share)| share.has_audio && active(share) && app.sound_sent.1.get(&share.id) != Some(audio)).map(|(audio, share)| (share.id.clone(), audio)).collect();
    // Holds before sends: a short gap, never the same sound twice.
    changes.sort_by_key(|(_, (send, _))| *send);
    for (id, (send, multi_only)) in changes {
        let _ = running.extras.send((view.generation, ExtraControl::Audio(id.clone(), send, multi_only)));
        app.sound_sent.1.insert(id, (send, multi_only));
    }
    let ids: HashSet<String> = app.shares.iter().map(|share| share.id.clone()).collect();
    app.sound_sent.1.retain(|id, _| ids.contains(id));
    let live: Vec<LiveShare> = app.shares.iter().filter(|share| active(share)).cloned().collect();
    if !view.multi_screen || live.is_empty() {
        // The server forgets the list when the main share stops.
        app.announced = None;
        return;
    }
    let infos = shares::infos(&live);
    if app.announced.as_ref() != Some(&(view.generation, infos.clone())) {
        let _ = running.extras.send((view.generation, ExtraControl::Announce(infos.clone())));
        app.announced = Some((view.generation, infos));
    }
}

pub fn sharing(view: &SessionView) -> bool {
    matches!(view.screen_state.as_str(), "active" | "pending" | "picking")
}

fn save_audio(app: &App) {
    startup::save_audio_prefs(&startup::AudioPrefs { output_muted: false, output_device: app.output_device.clone(), room_sounds_off: !app.room_sounds, usage_metrics_off: !app.metrics_on, share_border: app.share_border });
}

/// "Volume para você" as the engine has it: the saved one for voices, 100 when never set.
pub fn volume(app: &App, peer: &str, screen: bool) -> u8 {
    if screen {
        return app.screen_volumes.get(peer).copied().unwrap_or(100);
    }
    let name = app.view.participants.iter().find(|p| p.socket_id == peer).map(|p| p.username.as_str());
    name.and_then(|name| app.voice_volumes.get(name)).copied().unwrap_or(100)
}

fn send_volume(app: &mut App, peer: String, screen: bool, percent: u8) {
    app.sent_volumes.insert((peer.clone(), screen), percent);
    audio(app, AudioControl::Volume { peer_id: peer, volume: f64::from(percent) / 100.0, screen });
}

/// An audio command is on its way: the session has not counted it yet (a few ms) or the engine
/// has not answered. Past 2 s a stuck request stops blocking the button.
fn audio_busy(since_sent: Option<Duration>, pending: usize) -> bool {
    since_sent.is_some_and(|since| since < Duration::from_secs(2) && (pending > 0 || since < Duration::from_millis(300)))
}

fn audio(app: &mut App, control: AudioControl) {
    app.audio_sent = Some(Instant::now());
    // Volume and output commands go out on their own (ticks, reconnects): only the microphone's own counts.
    if let AudioControl::Microphone { enabled, .. } = &control {
        app.mic_attempt = *enabled;
    }
    if let Some(running) = &app.running {
        let _ = running.audio.send((app.view.generation, control));
    }
}

fn tick(app: &mut App) -> Task {
    let Some(running) = &app.running else { return Task::none() };
    app.view = running.view.lock().unwrap().clone();
    if app.view.room_sound.0 != app.heard_sound {
        app.heard_sound = app.view.room_sound.0;
        // After a server deploy everyone rejoins at once: one tone stands for the burst.
        let quiet = app.sound_at.is_none_or(|at| at.elapsed() >= Duration::from_millis(1_500));
        if let Some(sound) = app.view.room_sound.1.filter(|_| app.room_sounds && !app.output_muted && quiet) {
            app.sound_at = Some(Instant::now());
            sounds::play(sound, app.output_device.as_deref());
        }
    }
    app.joined |= app.view.local_socket_id.is_some();
    // A new camera error, or an audio error right after turning the microphone on, opens the help.
    let had_dialog = app.permission.is_some();
    let mut unfocus = Task::none();
    if app.view.camera_error != app.seen_camera_error {
        app.seen_camera_error.clone_from(&app.view.camera_error);
        // Still connecting is not a permission problem: that one stays a toast.
        if let Some(error) = app.view.camera_error.as_ref().filter(|error| !error.starts_with("NOT_CONNECTED")) {
            app.permission = Some((ui::permission::Media::Camera, ui::permission::help(ui::permission::Media::Camera, error)));
        }
    }
    if app.view.audio_error != app.seen_audio_error {
        app.seen_audio_error.clone_from(&app.view.audio_error);
        if let Some(error) = app.view.audio_error.as_ref().filter(|error| app.mic_attempt && !error.starts_with("NOT_CONNECTED")) {
            app.permission = Some((ui::permission::Media::Microphone, ui::permission::help(ui::permission::Media::Microphone, error)));
        }
    }
    if !had_dialog && app.permission.is_some() {
        // Like the wizard: Enter and Esc reach the dialog instead of the chat field.
        unfocus = Task::focus("permission-recovery");
        app.modal_at = Some(Instant::now());
    }
    let now = Instant::now();
    for p in &app.view.participants {
        let talking = app.view.speaking.contains(&p.socket_id);
        match app.speaking_since.get(&p.socket_id) {
            Some((was, _)) if *was == talking => {}
            // Someone first seen quiet has no ring to fade out (iced's flashed one for 120 ms).
            None if !talking => {
                app.speaking_since.insert(p.socket_id.clone(), (false, now.checked_sub(ui::motion::POP).unwrap_or(now)));
            }
            _ => {
                app.speaking_since.insert(p.socket_id.clone(), (talking, now));
            }
        }
    }
    let icons = [sharing(&app.view), camera_on(&app.view), app.view.microphone_enabled];
    for ((was, at), on) in app.dock_icons.iter_mut().zip(icons) {
        if *was != on {
            *was = on;
            *at = Some(now);
        }
    }
    let errors = room::errors(app).join(" · ");
    if errors != app.shown_errors {
        if !errors.is_empty() {
            app.notice = Some((errors.clone(), Instant::now(), Tone::Error));
            // What the user saw go wrong (camera, audio, share, connection), with the session around it.
            telemetry::warn(&format!("toast: {errors}"));
        }
        app.shown_errors = errors;
    }
    if app.view.local_socket_id.is_some() && !app.devices_requested {
        app.devices_requested = true;
        let _ = running.devices.send(app.view.generation);
    }
    if !sharing(&app.view) {
        if let Some(options) = app.pending_share.take() {
            app.share_options = Some(options.clone());
            let _ = running.screen.send((app.view.generation, Some(options)));
        }
    }
    let camera_off = matches!(app.view.camera_state.as_str(), "" | "ended");
    // A start refused before the engine (still connecting) leaves the state "" with an error: settled too.
    let screen_settled = app.view.screen_state == "active" || (matches!(app.view.screen_state.as_str(), "" | "ended") && app.view.screen_error.is_some());
    if camera_off && ((app.camera_after_share && screen_settled) || app.camera_restart) {
        app.camera_after_share = false;
        app.camera_restart = false;
        let _ = running.camera.send((app.view.generation, Some(app.camera_device.clone())));
    }
    // Saved volumes reach each peer's tracks, again after a reconnection (the engine forgets them).
    if app.volumes_generation != app.view.generation {
        app.volumes_generation = app.view.generation;
        app.sent_volumes.clear();
    }
    let local = app.view.local_socket_id.clone();
    let pending: Vec<(String, bool, u8)> = app
        .view
        .participants
        .iter()
        .filter(|p| Some(&p.socket_id) != local.as_ref())
        .flat_map(|p| [(p.socket_id.clone(), false), (p.socket_id.clone(), true)])
        .map(|(peer, screen)| {
            let want = volume(app, &peer, screen);
            (peer, screen, want)
        })
        .filter(|(peer, screen, want)| app.sent_volumes.get(&(peer.clone(), *screen)).copied().unwrap_or(100) != *want)
        .collect();
    for (peer, screen, percent) in pending {
        send_volume(app, peer, screen, percent);
    }
    // Every room starts with its sound on, as on the web; after a reconnection it stays as it was.
    // It waits for the device list, so a saved output that went away falls back to the default.
    let devices_ready = app.view.devices_loaded || app.view.devices_error.is_some();
    if app.view.local_socket_id.is_some() && devices_ready && app.output_generation != app.view.generation {
        app.output_generation = app.view.generation;
        if !app.output_muted && !app.view.output_enabled {
            audio(app, AudioControl::Output { enabled: true, device_id: app.output_device.clone() });
        }
    }
    // A server deploy or a dropped connection starts a new session without the local media;
    // what was on comes back on, so nobody has to share or unmute again.
    if app.view.local_socket_id.is_some() {
        if app.media_generation != app.view.generation {
            app.media_generation = app.view.generation;
            let (share, camera, mic) = std::mem::take(&mut app.media_before);
            if let Some(running) = &app.running {
                if let Some(options) = share {
                    app.share_height = options.height;
                    let _ = running.screen.send((app.view.generation, Some(options)));
                    // As in StartShare, the camera returns once the share is up.
                    app.camera_after_share = camera;
                } else if camera {
                    let _ = running.camera.send((app.view.generation, Some(app.camera_device.clone())));
                }
            }
            if mic {
                audio(app, AudioControl::Microphone { enabled: true, device_id: app.mic_device.clone() });
            }
        } else {
            let share = app.share_options.clone().filter(|_| sharing(&app.view));
            app.media_before = (share, camera_on(&app.view), app.view.microphone_enabled);
        }
    }
    if app.view.audio_pending == 0 {
        if app.mic_restart && !app.view.microphone_enabled {
            app.mic_restart = false;
            audio(app, AudioControl::Microphone { enabled: true, device_id: app.mic_device.clone() });
        }
        if app.output_restart && !app.view.output_enabled {
            app.output_restart = false;
            audio(app, AudioControl::Output { enabled: true, device_id: app.output_device.clone() });
        }
    }
    let Some(running) = &app.running else { return Task::none() };
    let view = &app.view;
    // A video that stopped keeps its last frame a moment, fading out in its slot (ui::motion::LEAVE).
    app.tiles.retain(|key, tile| {
        if is_shared(view, key) {
            tile.leaving_since = None;
            return true;
        }
        let since = *tile.leaving_since.get_or_insert(now);
        tile.has_frame && ui::motion::running(Some(since), ui::motion::LEAVE)
    });
    // New videos join the end, like the web .screen-tile list; a leaving one keeps its slot.
    let shared: Vec<TileKey> = videos(view);
    let tiles = &app.tiles;
    app.video_order.retain(|key| shared.contains(key) || tiles.contains_key(key));
    for key in shared {
        if !app.video_order.contains(&key) {
            app.video_order.push(key);
        }
    }
    if app.focused.as_ref().is_some_and(|key| !is_shared(view, key)) {
        app.focused = None;
    }
    if app.quality.seen != view.screen_quality_count {
        app.quality.seen = view.screen_quality_count;
        app.quality.read(view, &running.surface.lock().unwrap());
    }
    app.quality.refresh(view);
    if let Some(eased) = app.quality.ease.update(view.screen_state == "active", view.local_share.map(|(problem, _)| problem), app.profile, now) {
        let _ = running.share_profile.send((view.generation, eased, app.share_height));
        desktop_native::metrics::send("share_eased", &[("viewers", view.local_share.map_or(0, |(_, viewers)| viewers).to_string())]);
    }
    // Like the browser leaving fullscreen when the video element goes away.
    let windowed = if app.fullscreen.as_ref().is_some_and(|key| !is_shared(view, key)) { set_fullscreen(app, None) } else { Task::none() };
    // A share that ended takes its floating window back to the room.
    let windowed = if app.floating.as_ref().is_some_and(|key| !is_shared(&app.view, key)) { windowed.chain(set_floating(app, None)) } else { windowed };
    let tiles = &app.tiles;
    app.quality.drawn.retain(|key, _| tiles.contains_key(key));
    take_frames(app);
    unfocus.chain(windowed)
}

/// The newest frames onto their tiles' surfaces, which redraw the window themselves: true only
/// when a tile got its first frame, the one change the view has to be rebuilt for. Runs at 60 Hz
/// while a video plays, apart from `tick`, so a playing video doesn't rebuild the room 60 times a second.
pub fn take_frames(app: &mut App) -> bool {
    let Some(running) = &app.running else { return false };
    let view = &app.view;
    let now = Instant::now();
    // Take the newest frames off the surface; the tiles keep them until a newer one arrives.
    let frames: Vec<_> = {
        let mut surface = running.surface.lock().unwrap();
        let latest = std::mem::take(&mut surface.latest);
        latest
            .into_iter()
            .filter_map(|((peer, track), snapshot)| {
                // Our own capture shows under our socket id, like the web local tile.
                let local = match peer.as_str() {
                    LOCAL_SCREEN => Some(false),
                    LOCAL_CAMERA => Some(true),
                    _ => None,
                };
                if let Some(camera) = local {
                    return Some(((view.local_socket_id.clone()?, camera), snapshot));
                }
                if let Some(share) = peer.strip_prefix("local:").filter(|share| desktop_native::EXTRA_SHARES.contains(share)) {
                    return Some((extra_key(view.local_socket_id.as_deref()?, share), snapshot));
                }
                if let Some(share) = surface.extra(&peer, &track) {
                    return Some((extra_key(&peer, share), snapshot));
                }
                let camera = surface.kind(&peer, &track, view.screen_sharers.contains(&peer), view.camera_sharers.contains(&peer))?;
                Some(((peer, camera), snapshot))
            })
            .collect()
    };
    // Only the newest frame per tile is kept; its surface uploads it when the window draws.
    let mut first = false;
    for (key, snapshot) in frames {
        *app.quality.drawn.entry(key.clone()).or_default() += 1.0;
        app.sent += 1;
        let tile = app.tiles.entry(key).or_default();
        tile.shown_at.get_or_insert(now);
        first |= !tile.has_frame;
        tile.has_frame = true;
        tile.version = app.sent;
        ui::video::push(tile, &snapshot, tile.version);
    }
    first
}

/// The web's Picture-in-Picture: the room window itself shrinks to `key`'s video, on top of other
/// windows, and comes back to the room's size with None.
pub fn set_floating(app: &mut App, key: Option<TileKey>) -> Task {
    let was = app.floating.is_some();
    let windowed = set_fullscreen(app, None);
    app.floating = key;
    match (was, app.floating.is_some()) {
        (false, true) => windowed.chain(Task::window(Win::Floating(true))),
        (true, false) => windowed.chain(Task::window(Win::Floating(false))),
        _ => windowed,
    }
}

/// The window follows `app.fullscreen`; leaving it only touches a window that was fullscreen.
pub fn set_fullscreen(app: &mut App, key: Option<TileKey>) -> Task {
    let was = app.fullscreen.is_some();
    app.fullscreen = key;
    if was == app.fullscreen.is_some() {
        return Task::none();
    }
    Task::window(Win::Fullscreen(app.fullscreen.is_some()))
}

/// The web's ConnectionQuality: what each screen tile shows. Our own share's limit comes from the
/// session (`local_share`, which the room hears of too); a remote screen shows its sharer's report
/// (`share_reports`) or else what our inbound counters say.
#[derive(Default)]
pub struct Quality {
    seen: u64,
    /// Keyed by (peer, track), so a new receiver starts from fresh counters.
    receives: HashMap<(String, String), quality::ReceiveSample>,
    signals: HashMap<TileKey, quality::Signal>,
    /// The problem a tile shows, its label and the explanation its chip gives.
    pub shown: HashMap<TileKey, (quality::Problem, String, String)>,
    /// quality_problem goes out once per tile and kind: a link that flips counts once, not on every return.
    reported: std::collections::BTreeSet<(TileKey, quality::Problem)>,
    /// The encoder our screen last went out on (outbound-rtp encoderImplementation), for share_ended.
    encoder: Option<String>,
    /// media_health and stall logs from the same reads.
    health: desktop_native::health::Health,
    /// Our sharp share backing off to Balanced when the encoder can't keep up.
    ease: quality::Ease,
    /// Frames each tile took off the surface to draw, for media_health's ui_fps.
    drawn: HashMap<TileKey, f64>,
}

impl Quality {
    /// A new `screenQuality`: our inbound counters move each remote screen's signal along.
    fn read(&mut self, view: &SessionView, surface: &desktop_native::VideoFrames) {
        let empty = serde_json::Map::new();
        let peers = view.screen_quality.as_object().unwrap_or(&empty);
        let mut measured: HashMap<TileKey, Option<quality::Problem>> = HashMap::new();
        let mut receives = HashMap::new();
        for value in peers.values() {
            if let Some(encoder) = value.get("send").and_then(|send| send.get("encoder")).and_then(serde_json::Value::as_str).filter(|name| !name.is_empty()) {
                self.encoder = Some(encoder.to_owned());
            }
        }
        for (peer, value) in peers {
            for inbound in value.get("receive").and_then(serde_json::Value::as_array).into_iter().flatten() {
                let (Some(track), Some(sample)) = (inbound.get("track").and_then(serde_json::Value::as_str), quality::receive_sample(inbound)) else { continue };
                if surface.kind(peer, track, view.screen_sharers.contains(peer), view.camera_sharers.contains(peer)) != Some(false) {
                    continue;
                }
                let key = (peer.clone(), track.to_owned());
                let problem = self.receives.get(&key).and_then(|previous| quality::receive_problem(*previous, sample));
                receives.insert(key, sample);
                // A re-share leaves the old receiver idle next to the new one: the worst counts.
                let entry = measured.entry((peer.clone(), false)).or_default();
                *entry = [*entry, problem].into_iter().flatten().min();
            }
        }
        self.receives = receives;
        self.observe_health(view, surface, peers);
        self.signals.retain(|key, _| measured.contains_key(key));
        for (key, problem) in measured {
            self.signals.entry(key).or_default().update(problem);
        }
    }

    /// Our screen to each viewer and every remote screen we watch, as health readings.
    fn observe_health(&mut self, view: &SessionView, surface: &desktop_native::VideoFrames, peers: &serde_json::Map<String, serde_json::Value>) {
        use desktop_native::health::{Reading, Side};
        let Some(own) = view.local_socket_id.as_deref() else { return };
        let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |elapsed| elapsed.as_secs_f64() * 1000.0);
        let mut readings = Vec::new();
        for (peer, value) in peers {
            let link = value.get("link").unwrap_or(&serde_json::Value::Null);
            if view.screen_state == "active" {
                if let Some(reading) = value.get("send").filter(|send| !send.is_null()).and_then(|send| Reading::parse(Side::Send, send, link, at_ms)) {
                    readings.push((peer.clone(), Side::Send, "screen".to_owned(), reading));
                }
            }
            for inbound in value.get("receive").and_then(serde_json::Value::as_array).into_iter().flatten() {
                let Some(track) = inbound.get("track").and_then(serde_json::Value::as_str) else { continue };
                if surface.kind(peer, track, view.screen_sharers.contains(peer), view.camera_sharers.contains(peer)) != Some(false) {
                    continue;
                }
                if let Some(mut reading) = Reading::parse(Side::Receive, inbound, link, at_ms) {
                    reading.captured = self.drawn.get(&(peer.clone(), false)).copied();
                    readings.push((peer.clone(), Side::Receive, track.to_owned(), reading));
                }
            }
        }
        let viewers = readings.iter().filter(|(_, side, ..)| *side == Side::Send).count();
        for log in self.health.observe(own, readings, viewers) {
            log.send();
        }
    }

    /// Every tick: a sharer's report or our own share's limit can change between reads.
    fn refresh(&mut self, view: &SessionView) {
        let mut wanted: HashMap<TileKey, (quality::Problem, String, usize)> = HashMap::new();
        if let (Some(local), Some((problem, viewers))) = (&view.local_socket_id, view.local_share) {
            wanted.insert((local.clone(), false), (problem, String::new(), viewers));
        }
        for peer in &view.screen_sharers {
            let report = view.share_reports.get(peer).and_then(|problem| quality::Problem::from_peer(problem));
            let Some(problem) = report.or_else(|| self.signals.get(&(peer.clone(), false)).and_then(|signal| signal.shown)) else { continue };
            let name = view.participants.iter().find(|p| &p.socket_id == peer).map_or(peer.as_str(), |p| p.username.as_str());
            // Everyone but the sharer watches: the participants without them, us included.
            wanted.insert((peer.clone(), false), (problem, name.to_owned(), view.participants.len().saturating_sub(1)));
        }
        // A tile that stopped reporting must not keep a stale chip.
        self.shown.retain(|key, _| wanted.contains_key(key));
        for (key, (problem, name, viewers)) in wanted {
            if self.shown.get(&key).is_some_and(|(was, ..)| *was == problem) {
                continue;
            }
            // quality_problem: which problem, never who or where.
            if self.reported.insert((key.clone(), problem)) {
                desktop_native::metrics::send("quality_problem", &[("problem", format!("{problem:?}"))]);
            }
            self.shown.insert(key, (problem, problem.label(&name), problem.explanation(&name, viewers)));
        }
    }
}

/// The web's share_ended: how long, why, and which encoder carried it.
fn share_ended(app: &mut App, started: Instant, reason: &str) {
    let encoder = app.quality.encoder.clone().unwrap_or_else(|| "unknown".into());
    desktop_native::metrics::send("share_ended", &[("minutes", desktop_native::metrics::minutes_bucket(started.elapsed()).into()), ("reason", reason.into()), ("encoder", encoder)]);
}

/// Usage metrics read off the view each tick (desktop_native::metrics): share_started/ended,
/// room_joined with the room's size, and reconnected after a lost socket id.
fn usage_metrics(app: &mut App) {
    use desktop_native::metrics::{people_bucket, seconds_bucket, send};
    match (app.view.screen_state == "active", app.share_started_at) {
        (true, None) => {
            app.share_started_at = Some(Instant::now());
            let (source, audio) = app.last_share.as_ref().map_or(("unknown", "NONE"), |(source, audio)| {
                let window = source.kind == desktop_native::sources::SourceKind::Window;
                (if window { "window" } else { "screen" }, if !*audio { "NONE" } else if window { "PROCESS" } else { "SYSTEM" })
            });
            let preset = SharePreset::ALL.into_iter().find(|preset| preset.profile() == app.profile).map_or("CUSTOM".to_owned(), |preset| format!("{preset:?}").to_uppercase());
            send("share_started", &[("source", source.into()), ("preset", preset), ("audio", audio.into())]);
            app.shared_exe = app.last_share.as_ref().filter(|(source, _)| source.kind == desktop_native::sources::SourceKind::Window).and_then(|(source, _)| desktop_native::sources::exe_names().remove(&source.pid));
            app.follow = None;
        }
        (false, Some(started)) => {
            app.share_started_at = None;
            let reason = if std::mem::take(&mut app.stop_requested) { "user" } else { "ended" };
            share_ended(app, started, reason);
            let closed = reason == "ended" && app.view.screen_error.as_deref() == Some("window-closed");
            app.follow = app.shared_exe.take().filter(|_| closed).map(|exe| Follow { exe, since: Instant::now(), found: None });
        }
        _ => {}
    }
    if app.view.local_socket_id.is_some() {
        if let Some(lost) = app.lost_at.take() {
            send("reconnected", &[("seconds", seconds_bucket(lost.elapsed()).into())]);
        }
        if app.view.camera_state == "active" {
            feature_used(app, "camera");
        }
        if !app.room_sounds {
            feature_used(app, "sounds_off");
        }
        if !app.room_reported && !app.view.participants.is_empty() {
            app.room_reported = true;
            send("room_joined", &[("people", people_bucket(app.view.participants.len()).into())]);
        }
    } else if app.joined && app.lost_at.is_none() {
        app.lost_at = Some(Instant::now());
    }
}

pub fn set_share_border(on: bool) {
    #[cfg(windows)]
    desktop_capture::video::WINDOW_BORDER.store(on, std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(windows))]
    let _ = on;
}

/// The web's feature_used: the first use of a feature in this room, by its name only.
fn feature_used(app: &mut App, feature: &'static str) {
    if app.features_used.insert(feature) {
        desktop_native::metrics::send("feature_used", &[("feature", feature.into())]);
    }
}

/// Screens and cameras that are on, like the web .screen-tile list, ours (isLocal) included.
fn videos(view: &SessionView) -> Vec<TileKey> {
    let local = view.local_socket_id.as_deref();
    let own = local.into_iter().flat_map(|id| [(id.to_owned(), false), (id.to_owned(), true)]);
    let own_extras = local.into_iter().flat_map(|id| view.extra_states.keys().map(move |share| extra_key(id, share)));
    // A sharer's extra screens come right after its main one.
    let screens = view.screen_sharers.iter().flat_map(|peer| {
        let extras = view.remote_shares.get(peer).into_iter().flatten().filter(|s| s.stream_id != "screen").map(move |s| extra_key(peer, &s.stream_id));
        std::iter::once((peer.clone(), false)).chain(extras)
    });
    screens
        .chain(view.camera_sharers.iter().map(|peer| (peer.clone(), true)))
        .filter(|(peer, _)| Some(tile_owner(peer).0) != local)
        .chain(own)
        .chain(own_extras)
        .filter(|key| is_shared(view, key))
        .collect()
}

/// How far `peer`'s ring is toward "speaking", 0 to 1: it eases instead of blinking with each read.
pub fn speaking(app: &App, peer: &str) -> f32 {
    app.speaking_since.get(peer).map_or(0.0, |(on, at)| {
        let t = ui::motion::progress(*at, ui::motion::POP);
        if *on { t } else { 1.0 - t }
    })
}

/// Something is still moving, so the window redraws at 60 Hz (ui::motion).
pub fn animating(app: &App) -> bool {
    use ui::motion::{ENTER, ICON, LEAVE, POP, ROOM, SLIDE, running};
    let moving = running(app.entered, ROOM) || app.dock_icons.iter().any(|(_, at)| running(*at, ICON)) || app.wizard.as_ref().is_some_and(Wizard::animating);
    if moving {
        return true;
    }
    let tiles = app.tiles.values().any(|tile| running(tile.shown_at, ENTER) || tile.leaving_since.is_some());
    let speaking = app.speaking_since.values().any(|(_, at)| running(Some(*at), POP));
    // The notice slides in, then fades out at the end of its 6 s.
    let notice = app.notice.as_ref().is_some_and(|(_, at, _)| running(Some(*at), ENTER) || (at.elapsed() > Duration::from_secs(6) - LEAVE && at.elapsed() < Duration::from_secs(6)));
    tiles || speaking || notice || [app.popover_at, app.menu_opened].into_iter().any(|at| running(at, POP)) || running(app.modal_at, ENTER) || [app.chat_toggled, app.rail_toggled].into_iter().any(|at| running(at, SLIDE))
}

/// Like the web's .awake: the cursor moved in the last 3 s.
pub fn awake(app: &App) -> bool {
    app.cursor_moved.is_some_and(|at| at.elapsed() < Duration::from_secs(3))
}

/// A screen or camera that is still on: ours by the engine state, the others by the room's sharers.
pub fn is_shared(view: &SessionView, (peer, camera): &TileKey) -> bool {
    if let (owner, Some(share)) = tile_owner(peer) {
        return if Some(owner) == view.local_socket_id.as_deref() {
            view.extra_states.get(share).is_some_and(|state| state == "active")
        } else {
            view.screen_sharers.contains(owner) && view.remote_shares.get(owner).is_some_and(|shares| shares.iter().any(|s| s.stream_id == share))
        };
    }
    if Some(peer.as_str()) == view.local_socket_id.as_deref() {
        (if *camera { &view.camera_state } else { &view.screen_state }) == "active"
    } else if *camera {
        view.camera_sharers.contains(peer)
    } else {
        view.screen_sharers.contains(peer)
    }
}

fn start(room: String, name: String) -> Running {
    let endpoint = std::env::var("SCREENSHARE_WS").unwrap_or_else(|_| "wss://screen-share.fly.dev/".into());
    // STUN/TURN come from the server (ice-servers); SCREENSHARE_ENGINE_CONFIG, a local JSON file,
    // only matters for servers that do not send them.
    let config = std::env::var("SCREENSHARE_ENGINE_CONFIG")
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_else(|| r#"{"schemaVersion":1,"iceServers":[],"iceTransportPolicy":"all"}"#.into());
    let stop = Arc::new(AtomicBool::new(false));
    let view = Arc::new(Mutex::new(SessionView::default()));
    let surface = VideoSurface::default();
    let (chat, chat_rx) = channel();
    let (screen, screen_rx) = channel();
    let (camera, camera_rx) = channel();
    let (devices, devices_rx) = channel();
    let (audio, audio_rx) = channel();
    let (share_profile, share_profile_rx) = channel();
    let (extras, extras_rx) = channel();
    let ui = UiConnection {
        chat: chat_rx,
        screen: screen_rx,
        camera: camera_rx,
        devices: devices_rx,
        audio: audio_rx,
        share_profile: share_profile_rx,
        extras: Some(extras_rx),
        view: view.clone(),
        video_surface: surface.clone(),
    };
    let thread_stop = stop.clone();
    let thread = std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let result = runtime.block_on(run_controlled_with_ui(&endpoint, &room, &name, &config, 24 * 3600, thread_stop, None, Some(ui)));
        telemetry::info(&format!("session ended: {result:?}"));
        if let Err(error) = result {
            sentry::capture_message(&format!("session ended: {error}"), sentry::Level::Error);
        }
    });
    Running { stop, thread: Some(thread), chat, screen, camera, devices, audio, share_profile, extras, view, surface }
}

/// How often the session view is read: every frame while a video plays in a shown room or
/// something moves, else 10 times a second (the iced subscription's 16 and 100 ms).
pub fn tick_every(app: &App) -> Duration {
    Duration::from_millis(if app.visible && animating(app) { 16 } else { 100 })
}

/// A video shows in the room window, so its frames are taken at 60 Hz (iced's fast tick).
pub fn video_playing(app: &App) -> bool {
    !app.tiles.is_empty() && app.visible && !app.compact
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_link_joins_its_room() {
        assert_eq!(room_code(" https://screen-share.fly.dev/?roomId=4f8a2c1e "), "4f8a2c1e");
        assert_eq!(room_code("http://localhost:8080/?x=1&roomId=ab12&y=2#top"), "ab12");
        assert_eq!(room_code(" 4f8a2c1e "), "4f8a2c1e");
        assert_eq!(room_code("https://screen-share.fly.dev/?roomId="), "");
        assert_eq!(room_code("screenshare://join?roomId=4f8a2c1e"), "4f8a2c1e");
    }

    #[test]
    fn the_sound_button_waits_for_the_last_audio_command() {
        assert!(!audio_busy(None, 0), "nothing sent yet");
        assert!(audio_busy(Some(Duration::from_millis(50)), 0), "sent, not counted by the session yet");
        assert!(audio_busy(Some(Duration::from_millis(800)), 1), "the engine has not answered");
        assert!(!audio_busy(Some(Duration::from_millis(800)), 0), "answered");
        assert!(!audio_busy(Some(Duration::from_secs(3)), 1), "a stuck request stops blocking");
    }

    #[test]
    fn a_reconnection_turns_the_share_camera_and_mic_back_on() {
        let (chat, _chat) = channel();
        let (screen, screens) = channel();
        let (camera, cameras) = channel();
        let (devices, _devices) = channel();
        let (audio, audios) = channel();
        let (share_profile, _profiles) = channel();
        let (extras, _extras) = channel();
        let view = Arc::new(Mutex::new(SessionView {
            generation: 1,
            local_socket_id: Some("a".into()),
            screen_state: "active".into(),
            camera_state: "active".into(),
            microphone_enabled: true,
            ..Default::default()
        }));
        let running = Running { stop: Arc::default(), thread: None, chat, screen, camera, devices, audio, share_profile, extras, view: view.clone(), surface: VideoSurface::default() };
        let options = ScreenOptions::default();
        let mut app = App { running: Some(running), share_options: Some(options.clone()), ..Default::default() };
        let _ = tick(&mut app);
        let _ = tick(&mut app);
        assert!(screens.try_recv().is_err(), "nothing replayed on the first connection");
        // Dropped: a fresh view until the new socket joins, then generation 2 joined.
        *view.lock().unwrap() = SessionView { generation: 2, ..Default::default() };
        let _ = tick(&mut app);
        view.lock().unwrap().local_socket_id = Some("b".into());
        let _ = tick(&mut app);
        assert_eq!(screens.try_recv().unwrap(), (2, Some(options)));
        assert!(cameras.try_recv().is_err() && app.camera_after_share, "the camera waits for the share");
        assert!(audios.try_iter().any(|(generation, control)| generation == 2 && matches!(control, AudioControl::Microphone { enabled: true, .. })));
    }
}
