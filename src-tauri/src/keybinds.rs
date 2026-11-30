//! Rebinding MID's and HIGH's keyboard controls without touching either build.
//!
//! Both builds read the keyboard through a fixed table compiled into the host (the keyboard's stand-in
//! pad in crates/victory-hle/src/modules/gameinput.rs: `FALLBACK_BUTTONS` and `fallback()`), using
//! `GetAsyncKeyState`. MID is frozen and hash-pinned, so instead of changing that table, FurrVI
//! translates keys while a MID or HIGH game window is in front: a key the player bound is swallowed
//! and the game's own key for that action is sent in its place; a game key whose action was moved to
//! another key is swallowed. Everywhere else (other windows, custom builds, which have their own key
//! bindings menu) the keyboard is left alone.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// One of the game's keyboard actions: its id, the key the build uses, and which builds have it.
pub struct Action {
    pub id: &'static str,
    pub key: u8,
    pub mid: bool,
    pub high: bool,
}

const fn a(id: &'static str, key: u8, mid: bool, high: bool) -> Action {
    Action { id, key, mid, high }
}

/// The builds' table, as compiled in (MID: cool_fox-strong3; HIGH: trustno1-victory-nvidia).
/// MID leaves Arrow Up out (in GTA VI it opens the phone); HIGH maps it to the pad's Up.
pub const ACTIONS: &[Action] = &[
    a("moveUp", b'W', true, true),
    a("moveDown", b'S', true, true),
    a("moveLeft", b'A', true, true),
    a("moveRight", b'D', true, true),
    a("lookUp", b'I', true, true),
    a("lookDown", b'K', true, true),
    a("lookLeft", b'J', true, true),
    a("lookRight", b'L', true, true),
    a("a", 0x0D, true, true),  // Enter
    a("b", 0x08, true, true),  // Backspace
    a("x", b'X', true, true),
    a("y", b'Y', true, true),
    a("lb", b'Q', true, true),
    a("rb", b'E', true, true),
    a("lt", b'Z', true, true),
    a("rt", b'C', true, true),
    a("ls", b'F', true, true),
    a("rs", b'H', true, true),
    a("dpadUp", 0x26, false, true),
    a("dpadDown", 0x28, true, true),
    a("dpadLeft", 0x25, true, true),
    a("dpadRight", 0x27, true, true),
    a("menu", 0x1B, true, true), // Esc
    a("view", 0x09, true, true), // Tab
];

/// The player's keys, per build: action id → virtual key. Actions left out keep the build's key.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct KeybindsPrefs {
    pub mid: BTreeMap<String, u8>,
    pub high: BTreeMap<String, u8>,
}

/// The mouse buttons a bind can use, as virtual keys: left, right, middle, back (X1) and forward (X2).
pub const MOUSE_BUTTONS: [u8; 5] = [0x01, 0x02, 0x04, 0x05, 0x06];

/// Keys a bind can use: anything a keyboard sends and the mouse buttons, not Cancel (3), the Windows keys or the
/// left/right-specific modifier codes (they are folded into Shift, Ctrl and Alt).
pub fn usable(vk: u8) -> bool {
    MOUSE_BUTTONS.contains(&vk) || (vk > 6 && vk != 0xFF && !(0xA0..=0xA5).contains(&vk) && vk != 0x5B && vk != 0x5C)
}

/// A low-level mouse message as (virtual key of the button, released?). Moves and the wheel are no buttons.
pub fn mouse_button(msg: u32, mouse_data: u32) -> Option<(u8, bool)> {
    match msg {
        0x0201 => Some((0x01, false)), // WM_LBUTTONDOWN
        0x0202 => Some((0x01, true)),
        0x0204 => Some((0x02, false)), // WM_RBUTTONDOWN
        0x0205 => Some((0x02, true)),
        0x0207 => Some((0x04, false)), // WM_MBUTTONDOWN
        0x0208 => Some((0x04, true)),
        0x020B | 0x020C => {
            // WM_XBUTTONDOWN / UP: which one is in the high word
            let vk = match (mouse_data >> 16) & 0xFFFF {
                1 => 0x05,
                2 => 0x06,
                _ => return None,
            };
            Some((vk, msg == 0x020C))
        }
        _ => None,
    }
}

impl KeybindsPrefs {
    pub fn sanitize(&mut self) {
        for (binds, high) in [(&mut self.mid, false), (&mut self.high, true)] {
            binds.retain(|id, vk| ACTIONS.iter().any(|a| a.id == id && if high { a.high } else { a.mid }) && usable(*vk));
            // a bind that equals the build's own key is no bind
            binds.retain(|id, vk| ACTIONS.iter().find(|a| a.id == id).is_some_and(|a| a.key != *vk));
        }
    }
}

/// What the hook does for one build: keys it turns into the game's keys, and game keys it swallows.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Table {
    pub map: HashMap<u8, Vec<u8>>,
    pub block: HashSet<u8>,
}

impl Table {
    pub fn is_empty(&self) -> bool {
        self.map.is_empty() && self.block.is_empty()
    }
}

pub fn table(binds: &BTreeMap<String, u8>, high: bool) -> Table {
    let mut t = Table::default();
    let actions: Vec<&Action> = ACTIONS.iter().filter(|a| if high { a.high } else { a.mid }).collect();
    for action in &actions {
        if let Some(&key) = binds.get(action.id).filter(|k| **k != action.key && usable(**k)) {
            t.map.entry(key).or_default().push(action.key);
        }
    }
    // a game key whose action moved is swallowed, unless it is itself someone's new key
    for action in &actions {
        if binds.get(action.id).is_some_and(|k| *k != action.key) && !t.map.contains_key(&action.key) {
            t.block.insert(action.key);
        }
    }
    t
}

/// Shift, Ctrl and Alt arrive as their left/right codes; the game and the binds use the plain ones.
pub fn fold(vk: u8) -> u8 {
    match vk {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        v => v,
    }
}

#[cfg(windows)]
mod hook {
    use super::{fold, table, KeybindsPrefs, Table};
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::{Mutex, RwLock};
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, SetWindowsHookExW, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
        WM_KEYUP, WM_SYSKEYUP,
    };

    static TABLES: once_cell::sync::Lazy<RwLock<(Table, Table)>> = once_cell::sync::Lazy::new(|| RwLock::new(Default::default()));
    static ANY: AtomicBool = AtomicBool::new(false);
    /// a mouse button is bound (or blocked) for MID or HIGH: only then the mouse hook does anything
    static MOUSE: AtomicBool = AtomicBool::new(false);
    /// game keys FurrVI is holding down, so a release is never lost when the window changes
    static HELD: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    /// the last foreground window and whether it was MID (Some(false)) or HIGH (Some(true))
    static FOREGROUND: Mutex<(isize, Option<bool>)> = Mutex::new((0, None));

    pub fn update(prefs: &KeybindsPrefs) {
        let (mid, high) = (table(&prefs.mid, false), table(&prefs.high, true));
        ANY.store(!mid.is_empty() || !high.is_empty(), Relaxed);
        let mouse = |t: &Table| t.map.keys().chain(t.block.iter()).any(|k| super::MOUSE_BUTTONS.contains(k));
        MOUSE.store(mouse(&mid) || mouse(&high), Relaxed);
        *TABLES.write().unwrap_or_else(|e| e.into_inner()) = (mid, high);
    }

    fn game_in_front() -> Option<bool> {
        let hwnd: HWND = unsafe { GetForegroundWindow() };
        let mut cache = FOREGROUND.lock().unwrap_or_else(|e| e.into_inner());
        if cache.0 == hwnd.0 as isize {
            return cache.1;
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let mut tier = None;
        if pid != 0 {
            if let Ok(h) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                if unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.is_ok() {
                    let path = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
                    let exe = path.rsplit('\\').next().unwrap_or("");
                    tier = match exe {
                        "furrvi-mid.exe" => Some(false),
                        "furrvi-high.exe" | "victory-trustno1-nvidia.exe" => Some(true),
                        _ => None,
                    };
                }
                let _ = unsafe { CloseHandle(h) };
            }
        }
        *cache = (hwnd.0 as isize, tier);
        tier
    }

    fn send(vk: u8, up: bool) {
        let extended = matches!(vk, 0x21..=0x28 | 0x2D | 0x2E);
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk as u16), wScan: unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16, dwFlags: flags, time: 0, dwExtraInfo: 0 },
            },
        };
        unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|k| *k != vk);
        if !up {
            held.push(vk);
        }
    }

    /// A key or mouse button pressed / released by the player: true when FurrVI handled it (the game gets its
    /// own key instead, or nothing) and the original must be swallowed.
    fn handle(vk: u8, up: bool) -> bool {
        let tables = TABLES.read().unwrap_or_else(|e| e.into_inner());
        match game_in_front() {
            Some(high) => {
                let t = if high { &tables.1 } else { &tables.0 };
                if let Some(targets) = t.map.get(&vk) {
                    for &target in targets {
                        send(target, up);
                    }
                    return true;
                }
                t.block.contains(&vk)
            }
            None if up => {
                // released after the game lost focus: let go of what FurrVI pressed for it
                let held: Vec<u8> = HELD.lock().unwrap_or_else(|e| e.into_inner()).clone();
                for t in [&tables.0, &tables.1] {
                    if let Some(targets) = t.map.get(&vk) {
                        for &target in targets.iter().filter(|k| held.contains(k)) {
                            send(target, true);
                        }
                    }
                }
                false
            }
            None => false,
        }
    }

    unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && ANY.load(Relaxed) {
            let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            // our own (and every other) injected key goes through untouched
            if kb.flags.0 & LLKHF_INJECTED.0 == 0 {
                let up = wparam.0 as u32 == WM_KEYUP || wparam.0 as u32 == WM_SYSKEYUP;
                if handle(fold(kb.vkCode as u8), up) {
                    return LRESULT(1);
                }
            }
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    /// Mouse buttons bound to an action: only buttons someone bound are touched; moves and the wheel never.
    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && MOUSE.load(Relaxed) {
            let ms = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            // LLMHF_INJECTED (1): injected clicks go through untouched
            if ms.flags & 1 == 0 {
                if let Some((vk, up)) = super::mouse_button(wparam.0 as u32, ms.mouseData) {
                    if handle(vk, up) {
                        return LRESULT(1);
                    }
                }
            }
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    /// The hook lives on its own thread with a message loop (low-level hooks are called there).
    pub fn spawn() {
        std::thread::Builder::new()
            .name("furrvi-keybinds".into())
            .spawn(|| unsafe {
                let module = GetModuleHandleW(None).ok();
                let Ok(_hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc), module.map(Into::into), 0) else {
                    eprintln!("keybinds: the keyboard hook could not be installed");
                    return;
                };
                // mouse buttons as keys; the hook passes everything on while no button is bound
                if SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module.map(Into::into), 0).is_err() {
                    eprintln!("keybinds: the mouse hook could not be installed (mouse-button binds won't work)");
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
            })
            .ok();
    }
}

#[cfg(windows)]
pub use hook::{spawn, update};

#[cfg(not(windows))]
pub fn spawn() {}
#[cfg(not(windows))]
pub fn update(_: &KeybindsPrefs) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn binds(pairs: &[(&str, u8)]) -> BTreeMap<String, u8> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn a_moved_action_sends_the_game_key_and_frees_the_old_one() {
        // jump (A, Enter) on Space
        let t = table(&binds(&[("a", 0x20)]), true);
        assert_eq!(t.map.get(&0x20), Some(&vec![0x0D]));
        assert!(t.block.contains(&0x0D));
    }

    #[test]
    fn a_swap_needs_no_blocking() {
        // A on Backspace and B on Enter
        let t = table(&binds(&[("a", 0x08), ("b", 0x0D)]), false);
        assert_eq!(t.map.get(&0x08), Some(&vec![0x0D]));
        assert_eq!(t.map.get(&0x0D), Some(&vec![0x08]));
        assert!(t.block.is_empty());
    }

    #[test]
    fn unknown_or_unchanged_binds_do_nothing() {
        let mut p = KeybindsPrefs { mid: binds(&[("dpadUp", 0x20), ("nope", 0x41), ("y", b'Y'), ("x", 3)]), high: binds(&[("dpadUp", b'U')]) };
        p.sanitize();
        // MID has no Arrow Up action, Y on Y is no change, Cancel (3) is no key
        assert!(p.mid.is_empty());
        assert_eq!(p.high.get("dpadUp"), Some(&b'U'));
        assert!(table(&p.mid, false).is_empty());
    }

    #[test]
    fn mouse_buttons_are_keys() {
        // shoot on the left button, aim on the right
        let mut p = KeybindsPrefs { mid: BTreeMap::new(), high: binds(&[("rt", 0x01), ("lt", 0x02), ("ls", 0x06)]) };
        p.sanitize();
        assert_eq!(p.high.len(), 3);
        let t = table(&p.high, true);
        assert_eq!(t.map.get(&0x01), Some(&vec![b'C']));
        assert_eq!(t.map.get(&0x02), Some(&vec![b'Z']));
        assert_eq!(mouse_button(0x0201, 0), Some((0x01, false)));
        assert_eq!(mouse_button(0x0205, 0), Some((0x02, true)));
        assert_eq!(mouse_button(0x020C, 2 << 16), Some((0x06, true)));
        assert_eq!(mouse_button(0x0200, 0), None, "a move is no button");
        assert_eq!(mouse_button(0x020A, 120 << 16), None, "nor the wheel");
    }

    #[test]
    fn modifiers_fold_to_the_plain_keys() {
        assert_eq!(fold(0xA0), 0x10);
        assert_eq!(fold(0xA5), 0x12);
        assert_eq!(fold(b'W'), b'W');
    }
}
