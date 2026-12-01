// FurrVI window fix (added by the FurrVI launcher before building; 2026-12-01).
// The mouse belongs to the game only after a click in its picture: until then, and again after Alt or when another
// window comes to the front, the cursor is free (shown, not held in the picture, no camera turning), so the
// window's edges can be reached to resize or move it.
// `VICTORY_WINDOW_MODE=fullscreen` (the launcher's Window "Fullscreen"): while the game is in front the screen is
// switched to the picture's size (VICTORY_WINDOW_SIZE, the launcher's resolution) and the window kept on top over it; another window in front
// puts the desktop's mode back (Windows also does when the process ends).
static FURRVI_MOUSE_FREE: AtomicBool = AtomicBool::new(true);

fn furrvi_mouse_free() -> bool {
    FURRVI_MOUSE_FREE.load(Ordering::Relaxed)
}

fn furrvi_window_fix(hwnd: HWND, message: u32, wparam: WPARAM) {
    match message {
        wm::WM_LBUTTONDOWN if FURRVI_MOUSE_FREE.swap(false, Ordering::Relaxed) => keep_cursor(hwnd, true),
        wm::WM_SYSKEYDOWN if wparam == 0x12 => {
            FURRVI_MOUSE_FREE.store(true, Ordering::Relaxed);
            // SAFETY: a plain call.
            unsafe { wm::ClipCursor(std::ptr::null()) };
        }
        wm::WM_ACTIVATE => {
            let active = wparam & 0xFFFF != 0;
            if !active {
                FURRVI_MOUSE_FREE.store(true, Ordering::Relaxed);
            }
            if std::env::var("VICTORY_WINDOW_MODE").is_ok_and(|m| m.trim().eq_ignore_ascii_case("fullscreen")) {
                // SAFETY: our own top-level window.
                unsafe { furrvi_exclusive(hwnd, active) };
            }
        }
        _ => {}
    }
}

unsafe fn furrvi_exclusive(hwnd: HWND, on: bool) {
    use windows_sys::Win32::Graphics::Gdi::{ChangeDisplaySettingsExW, CDS_FULLSCREEN, DEVMODEW, DISP_CHANGE_SUCCESSFUL,
        DM_PELSHEIGHT, DM_PELSWIDTH, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    static SWITCHED: AtomicBool = AtomicBool::new(false);
    // SAFETY: plain calls on our own window; structures of the sizes the calls take.
    unsafe {
        if !wm::GetParent(hwnd).is_null() {
            return;
        }
        if on {
            let size = std::env::var("VICTORY_WINDOW_SIZE").ok().and_then(|v| {
                let (w, h) = v.trim().split_once(['x', 'X'])?;
                Some((w.trim().parse::<i32>().ok()?, h.trim().parse::<i32>().ok()?))
            });
            if let Some((w, h)) = size.filter(|&(w, h)| w > 0 && h > 0) {
                if (wm::GetSystemMetrics(wm::SM_CXSCREEN), wm::GetSystemMetrics(wm::SM_CYSCREEN)) != (w, h) {
                    let mut dm: DEVMODEW = std::mem::zeroed();
                    dm.dmSize = size_of::<DEVMODEW>() as u16;
                    dm.dmPelsWidth = w as u32;
                    dm.dmPelsHeight = h as u32;
                    dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT;
                    if ChangeDisplaySettingsExW(std::ptr::null(), &dm, std::ptr::null_mut(), CDS_FULLSCREEN, std::ptr::null()) == DISP_CHANGE_SUCCESSFUL {
                        SWITCHED.store(true, Ordering::Relaxed);
                    }
                }
            }
        } else if SWITCHED.swap(false, Ordering::Relaxed) {
            ChangeDisplaySettingsExW(std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), 0, std::ptr::null());
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return;
        }
        let m = info.rcMonitor;
        if on {
            let style = wm::GetWindowLongPtrW(hwnd, wm::GWL_STYLE) as u32;
            wm::SetWindowLongPtrW(hwnd, wm::GWL_STYLE, ((style & !wm::WS_OVERLAPPEDWINDOW) | wm::WS_POPUP) as isize);
        }
        let after = if on { wm::HWND_TOPMOST } else { wm::HWND_NOTOPMOST };
        wm::SetWindowPos(hwnd, after, m.left, m.top, m.right - m.left, m.bottom - m.top,
            wm::SWP_FRAMECHANGED | if on { 0 } else { wm::SWP_NOACTIVATE });
    }
}
