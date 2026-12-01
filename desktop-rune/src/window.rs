//! What the iced app did with window tasks (show_window, open_panel, taskbar, set_floating,
//! set_fullscreen): Rune's AppHandle and Tx for showing, hiding and fullscreen, and Win32 on our own
//! window for what Rune does not change at runtime (frame, always on top, taskbar button, bounds).
use rune::{AppHandle, Tx};

use crate::app::{App, Win};
use crate::ui::panel;

pub fn apply(win: Win, handle: &AppHandle<App>, tx: &mut Tx) {
    match win {
        Win::Show { was_compact } => {
            if was_compact {
                // Tauri centers it on its monitor; the cursor is on the one the user just clicked.
                imp::set_framed(true);
                imp::set_topmost(false);
                imp::center_on_cursor(1280.0, 780.0);
            }
            tx.set_full_screen(false);
            handle.open();
            if was_compact {
                imp::taskbar(true);
            }
        }
        Win::Panel { tray: (x, y, w, h), framed } => {
            tx.set_full_screen(false);
            if framed {
                imp::set_framed(false);
            }
            imp::set_topmost(true);
            imp::place_panel((x, y, w, h), panel::SIZE);
            handle.open();
            imp::taskbar(false);
        }
        Win::Hide => handle.hide(),
        Win::Floating(on) => {
            imp::set_topmost(on);
            tx.resize_window(if on { (480.0, 270.0) } else { (1280.0, 780.0) });
            if !on {
                handle.focus();
            }
        }
        Win::Fullscreen(on) => tx.set_full_screen(on),
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx},
        UI::{
            HiDpi::GetDpiForWindow,
            Shell::{ITaskbarList, TaskbarList},
            WindowsAndMessaging::{
                EnumWindows, GWL_STYLE, GetCursorPos, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
            },
        },
    };
    use windows::core::BOOL;

    /// Our window: the top-level window of this process titled as main.rs names it (the tray's
    /// hidden windows have no title).
    fn hwnd() -> Option<HWND> {
        unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
            let (mut pid, mut title) = (0, [0u16; 32]);
            // SAFETY: plain reads of a window handle EnumWindows gave us, into sized buffers.
            let len = unsafe {
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                GetWindowTextW(hwnd, &mut title)
            } as usize;
            if pid == std::process::id() && String::from_utf16_lossy(&title[..len]) == crate::TITLE {
                // SAFETY: `found` points at the Option below, alive for the whole EnumWindows call.
                unsafe { *(found.0 as *mut Option<HWND>) = Some(hwnd) };
                return BOOL(0);
            }
            BOOL(1)
        }
        let mut found: Option<HWND> = None;
        // SAFETY: the callback only writes through the pointer to `found`.
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut found as isize)) };
        found
    }

    const FRAME: u32 = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;

    pub fn set_framed(on: bool) {
        let Some(hwnd) = hwnd() else { return };
        // SAFETY: our own window, on its thread.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let style = if on { style | FRAME } else { style & !FRAME };
            SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }

    pub fn set_topmost(on: bool) {
        let Some(hwnd) = hwnd() else { return };
        // SAFETY: our own window.
        let _ = unsafe { SetWindowPos(hwnd, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }

    fn scale(hwnd: HWND) -> f64 {
        // SAFETY: our own window.
        f64::from(unsafe { GetDpiForWindow(hwnd) }.max(96)) / 96.0
    }

    fn set_bounds(hwnd: HWND, (x, y, w, h): (f64, f64, f64, f64)) {
        // SAFETY: our own window.
        let _ = unsafe { SetWindowPos(hwnd, None, x as i32, y as i32, w as i32, h as i32, SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    /// The work area (no taskbar) of the monitor holding a physical point.
    fn work_area(x: f64, y: f64) -> Option<(f64, f64, f64, f64)> {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: MonitorFromPoint always returns a monitor with DEFAULTTONEAREST; info is a sized out-parameter.
        let ok = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT { x: x as i32, y: y as i32 }, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() };
        let RECT { left, top, right, bottom } = info.rcWork;
        ok.then(|| (f64::from(left), f64::from(top), f64::from(right - left), f64::from(bottom - top)))
    }

    /// The room window back at 1280×780 points, shrunk to fit and centered on the cursor's monitor.
    pub fn center_on_cursor(width: f64, height: f64) {
        let Some(hwnd) = hwnd() else { return };
        let mut point = POINT::default();
        // SAFETY: a plain out-parameter.
        let _ = unsafe { GetCursorPos(&mut point) };
        let Some((x, y, w, h)) = work_area(f64::from(point.x), f64::from(point.y)) else { return };
        let s = scale(hwnd);
        let (pw, ph) = ((width * s).min(w), (height * s).min(h));
        set_bounds(hwnd, (x + (w - pw) / 2.0, y + (h - ph) / 2.0, pw, ph));
    }

    /// Tauri's present_window(compact): 430×660 by the tray icon, inside the work area.
    /// shortcut: positions use this window's scale; a tray on a monitor with another DPI lands slightly off.
    pub fn place_panel((x, y, w, h): (f64, f64, f64, f64), (width, height): (f32, f32)) {
        let Some(hwnd) = hwnd() else { return };
        let s = scale(hwnd);
        let size = (f64::from(width) * s, f64::from(height) * s);
        // Without a work area, right under the icon, as Tauri falls back.
        let (px, py) = work_area(x + w / 2.0, y + h / 2.0).map_or((x + w - size.0, y + h), |area| crate::ui::panel::position((x, y, w, h), size, area));
        set_bounds(hwnd, (px, py, size.0, size.1));
    }

    /// Tauri's set_skip_taskbar, done as winit does it (ITaskbarList): the panel has no taskbar
    /// button, the room window has. Called after the window is shown, since showing adds it back.
    pub fn focused() -> bool {
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        // SAFETY: no arguments.
        hwnd().is_some_and(|ours| unsafe { GetForegroundWindow() } == ours)
    }

    pub fn taskbar(shown: bool) {
        let Some(hwnd) = hwnd() else { return };
        // SAFETY: COM on the UI thread (already initialized there; a second init only adds a count).
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let Ok(list) = CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_INPROC_SERVER) else { return };
            if list.HrInit().is_ok() {
                let _ = if shown { list.AddTab(hwnd) } else { list.DeleteTab(hwnd) };
            }
        }
    }
}

/// shortcut: on macOS the panel opens wherever the window was and stays in the Dock; place it by
/// the menu bar icon when the Mac build matters.
#[cfg(not(windows))]
mod imp {
    pub fn set_framed(_: bool) {}
    pub fn set_topmost(_: bool) {}
    pub fn center_on_cursor(_: f64, _: f64) {}
    pub fn place_panel(_: (f64, f64, f64, f64), _: (f32, f32)) {}
    pub fn taskbar(_: bool) {}
    pub fn focused() -> bool {
        true
    }
}

/// Our window has the keyboard focus (the iced panel hid on window::Event::Unfocused).
pub fn focused() -> bool {
    imp::focused()
}
