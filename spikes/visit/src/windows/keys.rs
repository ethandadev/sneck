//! Presses keys and the mouse button.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
    VK_A, VK_BACK, VK_C, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT,
    VK_SPACE, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

const STEP: Duration = Duration::from_millis(4);

/// Windows names keys by meaning, so there is nothing to look up. The type is
/// here because macOS needs it.
#[derive(Clone, Copy)]
pub struct Layout;

impl Layout {
    pub fn read() -> Self {
        Self
    }
}

fn send(input: INPUT_0, kind: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_TYPE) {
    let input = INPUT {
        r#type: kind,
        Anonymous: input,
    };
    // SAFETY: one complete input of the size we state.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    sleep(STEP);
}

fn key(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) {
    let ki = KEYBDINPUT {
        wVk: key,
        wScan: scan,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: 0,
    };
    send(INPUT_0 { ki }, INPUT_KEYBOARD);
}

fn press(code: VIRTUAL_KEY, down: bool) {
    // Some programs look at the position of the key instead of its meaning.
    // SAFETY: any key code is allowed.
    let scan = unsafe { MapVirtualKeyW(code.0.into(), MAPVK_VK_TO_VSC) };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    if code == VK_RIGHT {
        // Tells the arrow key from the 6 of the number pad.
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    key(code, scan as u16, flags);
}

fn chord(modifiers: &[VIRTUAL_KEY], code: VIRTUAL_KEY) {
    for modifier in modifiers {
        press(*modifier, true);
    }
    press(code, true);
    press(code, false);
    for modifier in modifiers.iter().rev() {
        press(*modifier, false);
    }
}

/// Presses the hotkey about as long as a person does. `started` is told right
/// before the last key goes down.
pub fn hotkey(spare: bool, started: impl FnOnce()) {
    let both = [VK_CONTROL, VK_MENU];
    let modifiers = if spare { &both[..] } else { &both[1..] };
    for modifier in modifiers {
        press(*modifier, true);
    }
    started();
    press(VK_SPACE, true);
    sleep(Duration::from_millis(60));
    press(VK_SPACE, false);
    for modifier in modifiers.iter().rev() {
        press(*modifier, false);
    }
}

pub fn letter(letter: char) {
    let mut units = [0_u16; 2];
    for unit in letter.encode_utf16(&mut units) {
        key(VIRTUAL_KEY(0), *unit, KEYEVENTF_UNICODE);
        key(VIRTUAL_KEY(0), *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
    }
}

pub fn enter() {
    chord(&[], VK_RETURN);
}

pub fn delete() {
    chord(&[], VK_BACK);
}

/// Ends a selection without changing anything.
pub fn right() {
    chord(&[], VK_RIGHT);
}

pub fn paste(_: Layout) {
    chord(&[VK_CONTROL], VK_V);
}

pub fn select_all(_: Layout) {
    chord(&[VK_CONTROL], VK_A);
}

pub fn copy(_: Layout) {
    chord(&[VK_CONTROL], VK_C);
}

fn is_down(code: VIRTUAL_KEY) -> bool {
    // SAFETY: any key code is allowed.
    let state = unsafe { GetAsyncKeyState(code.0.into()) };
    // The highest bit says that it is down.
    state < 0
}

/// Whether no key is down that would change what a paste means.
pub fn all_up() -> bool {
    ![
        VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_SPACE, VK_RETURN,
    ]
    .into_iter()
    .any(is_down)
}

/// Lets go of the keys that this module presses, if they count as down. A test that
/// ends between two key events leaves them like that.
pub fn release() {
    for code in [VK_CONTROL, VK_MENU, VK_SPACE, VK_RETURN, VK_BACK, VK_RIGHT] {
        if is_down(code) {
            press(code, false);
        }
    }
}

/// Where the pointer is, in pixels.
pub fn pointer() -> (f64, f64) {
    let mut point = POINT::default();
    // SAFETY: `point` is a valid place for the answer. On failure it stays at 0.
    let _ = unsafe { GetCursorPos(&mut point) };
    (point.x.into(), point.y.into())
}

pub fn move_pointer((x, y): (f64, f64)) {
    // SAFETY: Windows keeps the pointer on a screen. If a program holds the
    // pointer, it stays, and the click test then reports a miss.
    let _ = unsafe { SetCursorPos(x.round() as i32, y.round() as i32) };
    sleep(Duration::from_millis(15));
}

fn button(flags: MOUSE_EVENT_FLAGS) {
    let mi = MOUSEINPUT {
        dwFlags: flags,
        ..MOUSEINPUT::default()
    };
    send(INPUT_0 { mi }, INPUT_MOUSE);
}

pub fn click(at: (f64, f64)) {
    move_pointer(at);
    button(MOUSEEVENTF_LEFTDOWN);
    button(MOUSEEVENTF_LEFTUP);
    sleep(Duration::from_millis(15));
}
