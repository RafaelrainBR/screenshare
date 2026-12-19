//! Screenshare desktop with its UI in Rune: the shell around app.rs (desktop-native/src/main.rs's
//! state and update), with iced's subscriptions as `poll` timers and its window tasks in window.rs.
// Release builds are a GUI app on Windows: no console window behind it. Debug builds keep it for the logs.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod shares;
mod ui;
mod window;
// The iced app's modules without iced in them, shared as they are until the iced app goes.
#[path = "../../desktop-native/src/sounds.rs"]
mod sounds;
#[path = "../../desktop-native/src/startup.rs"]
mod startup;
#[path = "../../desktop-native/src/telemetry.rs"]
mod telemetry;
#[path = "../../desktop-native/src/tray.rs"]
mod tray;
#[path = "../../desktop-native/src/updater.rs"]
mod updater;

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rune::{App as Shell, AppHandle, AppSpec, CloseResponse, Cx, El, FontSmoothing, KeyEvent, Tx, el};

use app::{App, Effect, Message, Task};
use ui::{feedback, join, panel, room, theme};

pub const TITLE: &str = "Screenshare";
const LOGO: &[u8] = include_bytes!("../../client/src/jsMain/resources/brand/screenshare-logo-on-dark.svg");

/// The running app, for work that finishes off the UI thread. Unset in headless runs and tests,
/// where that work does not run.
static HANDLE: OnceLock<AppHandle<App>> = OnceLock::new();

thread_local! {
    static LOGO_PIXELS: rune::Pixels = logo();
}

/// Runs `message` through update, then what it asked for.
pub fn dispatch(app: &mut App, message: Message, tx: &mut Tx) {
    let task = app::update(app, message);
    run(app, task, tx);
}

fn run(app: &mut App, Task(effects): Task, tx: &mut Tx) {
    for effect in effects {
        match effect {
            Effect::Focus(id) if [app::NAME_INPUT, room::CHAT_INPUT, feedback::INPUT, join::ROOM_INPUT].contains(&id) => tx.focus(id, false),
            // Focusing an id nobody has unfocuses the field behind a modal, so its keys reach the app.
            Effect::Focus(_) => tx.blur(),
            Effect::Window(win) => {
                if let Some(handle) = HANDLE.get() {
                    window::apply(win, handle, tx);
                }
            }
            Effect::Copy(text) => {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    let _ = clipboard.set_text(text);
                }
            }
            Effect::Exit => {
                app.running = None;
                tx.quit();
            }
            Effect::Spawn(work) => {
                let Some(handle) = HANDLE.get().cloned() else { continue };
                std::thread::spawn(move || {
                    let message = work();
                    handle.update(move |app, tx| dispatch(app, message, tx));
                });
            }
        }
    }
}

/// iced's subscriptions: each timer sends its message when due; the next one wakes the loop.
fn poll(app: &mut App, _: f64, tx: &mut Tx) -> bool {
    let now = Instant::now();
    let headless = rune::is_headless();
    let due = |last: &mut Option<Instant>, every: Duration| {
        let ready = last.is_none_or(|at| now.duration_since(at) >= every);
        if ready {
            *last = Some(now);
        }
        ready
    };
    let mut messages = Vec::new();
    // Tray clicks and a second launch's "show" request.
    if !headless && due(&mut app.timers.tray, Duration::from_millis(100)) {
        messages.push(Message::TrayPoll);
    }
    if !headless && due(&mut app.timers.update, Duration::from_secs(6 * 3600)) {
        messages.push(Message::CheckUpdate);
    }
    let tick = app::tick_every(app);
    if app.running.is_some() && due(&mut app.timers.tick, tick) {
        messages.push(Message::Tick);
    }
    if app.follow.is_some() && due(&mut app.timers.follow, Duration::from_secs(2)) {
        messages.push(Message::FollowPoll);
    }
    // Like the web wizard: windows that open or close show up while it is open.
    if app.wizard.is_some() && !headless && due(&mut app.timers.sources, Duration::from_secs(2)) {
        messages.push(Message::RefreshSources(false));
    }
    // The panel hides when another window takes the focus, like the Tauri panel.
    if app.compact && app.visible && !headless && !window::focused() {
        messages.push(Message::PanelBlur);
    }
    let mut changed = !messages.is_empty();
    for message in messages {
        dispatch(app, message, tx);
    }
    let video = app::video_playing(app);
    if video && due(&mut app.timers.frames, Duration::from_millis(16)) {
        changed |= app::take_frames(app);
    }
    if !headless {
        tx.wake_after(if video { Duration::from_millis(16) } else if app.running.is_some() { tick } else { Duration::from_millis(100) });
    }
    changed
}

fn on_key(app: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    match app::shortcut(app, event) {
        Some(task) => {
            run(app, task, tx);
            true
        }
        None => false,
    }
}

fn close_request(app: &mut App, tx: &mut Tx) -> CloseResponse {
    dispatch(app, Message::CloseRequested, tx);
    CloseResponse::Defer
}

fn view(app: &App, _: &mut Cx<App>) -> El {
    let screen = if app.compact {
        panel::view(app)
    } else if let Some(key) = app.floating.as_ref().filter(|_| app.running.is_some()) {
        room::floating(app, key)
    } else if app.running.is_some() {
        room::view(app)
    } else {
        LOGO_PIXELS.with(|logo| join::view(app, logo))
    };
    let mut root = el().w_full().h_full().fill(theme::BG()).on_layout(|app: &mut App, rect: [f32; 4]| app.size = (rect[2], rect[3])).child(screen.w_full().h_full());
    if let Some(draft) = &app.feedback {
        root = root.child(feedback::view(draft, app.feedback_reason));
    }
    root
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

/// The first state. Headless runs (snapshots, tests) never read the user's files: their pictures
/// get published.
fn init() -> App {
    if rune::is_headless() {
        return app::sample();
    }
    app::boot()
}

/// DirectWrite (Chromium's text) on Windows, chosen at PORTÃO 1; `SS_TEXT=<mode>` picks another
/// for headless comparisons.
fn smoothing() -> FontSmoothing {
    let chosen = std::env::var("SS_TEXT").ok().and_then(|name| FontSmoothing::ALL.into_iter().find(|mode| format!("{mode:?}") == name));
    chosen.unwrap_or(if cfg!(windows) { FontSmoothing::DirectWrite } else { FontSmoothing::WindfoilChromium })
}

/// `--snap x.png --scene <name>` (debug builds): every screen with made-up people and sources.
const SCENES: &[(&str, fn(&mut App))] = &[
    ("join", |_| {}),
    ("join-first", |app| {
        app.rooms.clear();
        app.name = rune::TextEdit::new("");
    }),
    ("join-profile", |app| app.editing_profile = true),
    ("room", app::sample_room),
    ("room-video", app::sample_video),
    ("dock-share-menu", |app| {
        app::sample_room(app);
        app.share_menu = Some(ui::profile::Menu::Main);
    }),
    ("dock-output", |app| {
        app::sample_room(app);
        app.device_picker = Some(ui::dock::Picker::Output);
    }),
    ("dock-mic", |app| {
        app::sample_room_with(app, |view| {
            view.microphone_enabled = true;
            view.local_level = 0.12;
        });
        app.device_picker = Some(ui::dock::Picker::Microphone);
    }),
    ("peer-menu", |app| {
        app::sample_room(app);
        app.menu_at = Some((700.0, 300.0));
        app.peer_options = Some(("b".into(), None));
    }),
    ("wizard", app::sample_wizard),
    ("wizard-advanced", |app| {
        app::sample_wizard(app);
        app.advanced = true;
    }),
    ("permission", |app| {
        app::sample_room(app);
        app.permission = Some((ui::permission::Media::Camera, ui::permission::help(ui::permission::Media::Camera, "PERMISSION_DENIED: x")));
    }),
    ("leave-confirm", |app| {
        app::sample_room(app);
        app.confirm_leave = true;
    }),
    ("feedback", |app| {
        app::sample_video(app);
        app.feedback = Some(rune::TextEdit::new(""));
        app.feedback_reason = Some(0);
    }),
    ("panel", |app| {
        app::sample_room_with(app, |view| {
            view.screen_sharers.insert("b".into());
        });
        app.compact = true;
    }),
    ("floating", |app| {
        app::sample_video(app);
        app.floating = Some(("b".into(), false));
    }),
    ("notice", |app| {
        app::sample_room(app);
        app.notice = Some(("Link da sala copiado".into(), Instant::now() - Duration::from_secs(1), app::Tone::Done));
    }),
];

fn main() {
    let headless = rune::is_headless();
    // Flushes what is queued when main returns.
    let _telemetry = (!headless).then(|| {
        telemetry::redirect_stderr();
        let guard = telemetry::init();
        telemetry::watch_memory();
        telemetry::info(&format!("started {} (rune)", option_env!("SENTRY_RELEASE").unwrap_or(concat!("dev ", env!("CARGO_PKG_VERSION")))));
        updater::wait_for_replaced();
        guard
    });
    if !headless && !startup::first_instance() {
        return;
    }
    let spec = AppSpec {
        min_size: Some((420.0, 400.0)),
        scenes: SCENES,
        fonts: &[theme::BARLOW, theme::BARLOW_BOLD],
        families: ("Barlow", "Consolas"),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new(TITLE, (1280.0, 780.0), init, view)
    };
    let mut shell = Shell::new(spec).keep_running().on_close_request(close_request).font_smoothing(smoothing());
    // A login launch starts in the tray; start_up shows the window when there is nothing to rejoin.
    if !headless && startup::launched_at_login() {
        shell = shell.windowless();
    }
    if !headless {
        let handle = shell.handle();
        let _ = HANDLE.set(handle.clone());
        // The tray belongs to the thread that pumps its messages: this one, Rune's UI thread.
        let has_tray = tray::install();
        handle.update(move |app, tx| {
            app.has_tray = has_tray;
            let task = app::start_up(app);
            run(app, task, tx);
        });
    }
    shell.run();
}

#[cfg(test)]
mod tests {
    use rune::{Env, Runtime};

    use super::*;

    fn runtime(scene: fn(&mut App)) -> Runtime<App> {
        let mut app = app::sample();
        scene(&mut app);
        let mut rt = Runtime::new(app, view, (1280.0, 780.0), Env { system_dark: true, scale: 1.0 });
        rt.frame(0.0);
        rt
    }

    fn click(rt: &mut Runtime<App>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn the_join_button_waits_for_a_name() {
        let mut rt = runtime(|app| app.name = rune::TextEdit::new("  "));
        click(&mut rt, "join");
        assert!(rt.state.running.is_none(), "no name, no room");
    }

    #[test]
    fn the_dock_turns_the_microphone_on() {
        let mut rt = runtime(app::sample_room);
        assert!(!rt.state.mic_attempt);
        click(&mut rt, "mic");
        assert!(rt.state.mic_attempt, "the microphone was asked to turn on");
    }

    #[test]
    fn the_share_chevron_opens_its_menu_and_a_click_outside_closes_it() {
        let mut rt = runtime(app::sample_room);
        click(&mut rt, "share-picker");
        assert_eq!(rt.state.share_menu, Some(ui::profile::Menu::Main));
        rt.pointer_down(600.0, 200.0);
        rt.pointer_up(600.0, 200.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.share_menu, None);
    }

    #[test]
    fn a_click_on_a_source_picks_it() {
        let mut rt = runtime(app::sample_wizard);
        click(&mut rt, "tab-Telas");
        click(&mut rt, "source-s1");
        assert_eq!(rt.state.wizard.as_ref().and_then(|w| w.selected.as_ref()).map(|s| s.id.as_str()), Some("s1"));
    }

    #[test]
    fn the_rail_folds_away() {
        let mut rt = runtime(app::sample_room);
        assert!(rt.find("avatar-b").is_some(), "people without a video sit in the rail");
        rt.state.rail_hidden = true;
        rt.frame(1.0);
        assert!(rt.find("avatar-b").is_none());
    }
}
