use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug)]
pub enum HookAction {
    NextMode,
    PrevMode,
    JumpSlot(usize),
}

struct HookState {
    presses: Vec<usize>,
    actions: Vec<HookAction>,
    last_seen: [Option<Instant>; 84],
}

static HOOK_STATE: OnceLock<Arc<Mutex<HookState>>> = OnceLock::new();

fn vk_to_lamp(vk: u32) -> Option<usize> {
    match vk {
        0x1B => Some(0),  // Esc
        0x70 => Some(1),  // F1
        0x71 => Some(2),
        0x72 => Some(3),
        0x73 => Some(4),
        0x74 => Some(5),
        0x75 => Some(6),
        0x76 => Some(7),
        0x77 => Some(8),
        0x78 => Some(9),
        0x79 => Some(10),
        0x7A => Some(11),
        0x7B => Some(12), // F12
        0x2C => Some(13), // PrtSc
        0x91 => Some(14), // ScrLk
        0x2E => Some(15), // Del
        0xC0 => Some(30), // ~
        0x31 => Some(29), // 1
        0x32 => Some(28),
        0x33 => Some(27),
        0x34 => Some(26),
        0x35 => Some(25),
        0x36 => Some(24),
        0x37 => Some(23),
        0x38 => Some(22),
        0x39 => Some(21),
        0x30 => Some(20), // 0
        0xBD => Some(19), // -
        0xBB => Some(18), // =
        0x08 => Some(17), // Bksp
        0x24 => Some(16), // Home
        0x09 => Some(31), // Tab
        0x51 => Some(32), // Q
        0x57 => Some(33), // W
        0x45 => Some(34), // E
        0x52 => Some(35), // R
        0x54 => Some(36), // T
        0x59 => Some(37), // Y
        0x55 => Some(38), // U
        0x49 => Some(39), // I
        0x4F => Some(40), // O
        0x50 => Some(41), // P
        0xDB => Some(42), // [
        0xDD => Some(43), // ]
        0xDC => Some(44), // \
        0x21 => Some(45), // PgUp
        0x14 => Some(59), // Caps
        0x41 => Some(58), // A
        0x53 => Some(57), // S
        0x44 => Some(56), // D
        0x46 => Some(55), // F
        0x47 => Some(54), // G
        0x48 => Some(53), // H
        0x4A => Some(52), // J
        0x4B => Some(51), // K
        0x4C => Some(50), // L
        0xBA => Some(49), // ;
        0xDE => Some(48), // '
        0x0D => Some(47), // Enter
        0x22 => Some(46), // PgDn
        0xA0 | 0x10 => Some(60), // LShift
        0x5A => Some(61), // Z
        0x58 => Some(62), // X
        0x43 => Some(63), // C
        0x56 => Some(64), // V
        0x42 => Some(65), // B
        0x4E => Some(66), // N
        0x4D => Some(67), // M
        0xBC => Some(68), // ,
        0xBE => Some(69), // .
        0xBF => Some(70), // /
        0xA1 => Some(71), // RShift
        0x26 => Some(72), // Up
        0x23 => Some(73), // End
        0xA2 | 0x11 => Some(83), // LCtrl
        0x5B => Some(82), // Win
        0xA4 | 0x12 => Some(81), // LAlt
        0x20 => Some(80), // Space
        0xA5 => Some(79), // RAlt
        0xA3 => Some(77), // RCtrl
        0x25 => Some(76), // Left
        0x28 => Some(75), // Down
        0x27 => Some(74), // Right
        _ => None,
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        let vk = kb.vkCode;
        let msg = wparam as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        match vk {
            0xA2 | 0xA3 | 0x11 => {
                if is_down { CTRL_DOWN.store(true, Ordering::Relaxed); }
                else if is_up { CTRL_DOWN.store(false, Ordering::Relaxed); }
            }
            0xA4 | 0xA5 | 0x12 => {
                if is_down { ALT_DOWN.store(true, Ordering::Relaxed); }
                else if is_up { ALT_DOWN.store(false, Ordering::Relaxed); }
            }
            _ => {}
        }

        if is_down {
            let async_ctrl = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
            let async_alt = (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
            if !async_ctrl { CTRL_DOWN.store(false, Ordering::Relaxed); }
            if !async_alt { ALT_DOWN.store(false, Ordering::Relaxed); }
            let ctrl = CTRL_DOWN.load(Ordering::Relaxed) && async_ctrl;
            let alt = (ALT_DOWN.load(Ordering::Relaxed) && async_alt) || (kb.flags & 0x20) != 0;

            if let Some(state_lock) = HOOK_STATE.get() {
                if let Ok(mut st) = state_lock.lock() {
                    let is_hotkey = ctrl && alt && matches!(vk, 0x25..=0x28 | 0x30..=0x39);
                    if is_hotkey {
                        match vk {
                            0x27 | 0x26 => st.actions.push(HookAction::NextMode), // Right / Up
                            0x25 | 0x28 => st.actions.push(HookAction::PrevMode), // Left / Down
                            0x31..=0x39 => st.actions.push(HookAction::JumpSlot((vk - 0x31) as usize)),
                            0x30 => st.actions.push(HookAction::JumpSlot(9)),
                            _ => {}
                        }
                    } else if let Some(lamp) = vk_to_lamp(vk) {
                        st.presses.push(lamp);
                        if lamp < 84 { st.last_seen[lamp] = Some(Instant::now()); }
                    }
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn push_vk(vk: u32) {
    if let Some(lamp) = vk_to_lamp(vk) {
        if let Some(state_lock) = HOOK_STATE.get() {
            if let Ok(mut st) = state_lock.lock() {
                let now = Instant::now();
                let recent = lamp < 84
                    && st.last_seen[lamp]
                        .map(|t| now.duration_since(t) < Duration::from_millis(60))
                        .unwrap_or(false);
                if !recent {
                    st.presses.push(lamp);
                    if lamp < 84 { st.last_seen[lamp] = Some(now); }
                }
            }
        }
    }
}

pub fn start_global_hook() {
    HOOK_STATE.get_or_init(|| {
        let state = Arc::new(Mutex::new(HookState {
            presses: Vec::new(),
            actions: Vec::new(),
            last_seen: [None; 84],
        }));
        thread::spawn(|| unsafe {
            let _hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), std::ptr::null_mut(), 0);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        state
    });
}

pub fn drain_input() -> (Vec<usize>, Vec<HookAction>) {
    if let Some(state_lock) = HOOK_STATE.get() {
        if let Ok(mut st) = state_lock.lock() {
            let p = std::mem::take(&mut st.presses);
            let a = std::mem::take(&mut st.actions);
            return (p, a);
        }
    }
    (Vec::new(), Vec::new())
}
