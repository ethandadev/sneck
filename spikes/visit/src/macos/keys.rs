//! Presses keys and the mouse button. All of it needs the Accessibility
//! permission.

use std::thread::sleep;
use std::time::Duration;

use objc2_app_kit::{NSEvent, NSEventModifierFlags};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGKeyCode, CGMouseButton,
};

const COMMAND: CGKeyCode = 55;
const OPTION: CGKeyCode = 58;
const CONTROL: CGKeyCode = 59;
const SPACE: CGKeyCode = 49;
const RETURN: CGKeyCode = 36;
const DELETE: CGKeyCode = 51;
const RIGHT: CGKeyCode = 124;
/// Between two key events, so that each arrives on its own.
const STEP: Duration = Duration::from_millis(4);

/// The keys of a layout that hold V, A, C and Q while Command is down.
#[derive(Clone, Copy)]
pub struct Layout {
    pub v: CGKeyCode,
    pub a: CGKeyCode,
    pub c: CGKeyCode,
    pub q: CGKeyCode,
}

impl Layout {
    /// Call it on the main thread, because it asks for the keyboard layout.
    pub fn read() -> Self {
        let find = |letter: &str, usual: CGKeyCode| {
            (0..=50)
                .find(|code| {
                    CGEvent::new_keyboard_event(None, *code, true)
                        .and_then(|event| NSEvent::eventWithCGEvent(&event))
                        .and_then(|event| {
                            event.charactersByApplyingModifiers(NSEventModifierFlags::Command)
                        })
                        .is_some_and(|text| text.to_string() == letter)
                })
                .unwrap_or(usual)
        };
        Self {
            v: find("v", 9),
            a: find("a", 0),
            c: find("c", 8),
            q: find("q", 12),
        }
    }
}

fn post(code: CGKeyCode, down: bool, flags: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
    CGEvent::set_flags(event.as_deref(), flags);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    sleep(STEP);
}

fn chord(modifiers: &[(CGKeyCode, CGEventFlags)], code: CGKeyCode, held: Duration) {
    let mut flags = CGEventFlags::empty();
    for (modifier, flag) in modifiers {
        flags |= *flag;
        post(*modifier, true, flags);
    }
    post(code, true, flags);
    sleep(held);
    post(code, false, flags);
    for (modifier, flag) in modifiers.iter().rev() {
        flags -= *flag;
        post(*modifier, false, flags);
    }
}

const WITH_COMMAND: (CGKeyCode, CGEventFlags) = (COMMAND, CGEventFlags::MaskCommand);
const WITH_OPTION: (CGKeyCode, CGEventFlags) = (OPTION, CGEventFlags::MaskAlternate);
const WITH_CONTROL: (CGKeyCode, CGEventFlags) = (CONTROL, CGEventFlags::MaskControl);

/// Presses the hotkey about as long as a person does. `started` is told right
/// before the last key goes down.
pub fn hotkey(spare: bool, started: impl FnOnce()) {
    let with_control = [WITH_CONTROL, WITH_OPTION];
    let modifiers = if spare {
        &with_control[..]
    } else {
        &with_control[1..]
    };
    let mut flags = CGEventFlags::empty();
    for (modifier, flag) in modifiers {
        flags |= *flag;
        post(*modifier, true, flags);
    }
    started();
    post(SPACE, true, flags);
    sleep(Duration::from_millis(60));
    post(SPACE, false, flags);
    for (modifier, flag) in modifiers.iter().rev() {
        flags -= *flag;
        post(*modifier, false, flags);
    }
}

pub fn letter(letter: char) {
    let mut units = [0_u16; 2];
    let units = letter.encode_utf16(&mut units);
    for down in [true, false] {
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
        let event = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
        CGEvent::set_flags(event.as_deref(), CGEventFlags::empty());
        // SAFETY: the text has as many units as we say.
        unsafe {
            CGEvent::keyboard_set_unicode_string(
                event.as_deref(),
                units.len() as _,
                units.as_ptr(),
            );
        }
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        sleep(STEP);
    }
}

pub fn enter() {
    chord(&[], RETURN, STEP);
}

pub fn delete() {
    chord(&[], DELETE, STEP);
}

/// Ends a selection without changing anything.
pub fn right() {
    chord(&[], RIGHT, STEP);
}

pub fn paste(layout: Layout) {
    chord(&[WITH_COMMAND], layout.v, STEP);
}

pub fn select_all(layout: Layout) {
    chord(&[WITH_COMMAND], layout.a, STEP);
}

pub fn copy(layout: Layout) {
    chord(&[WITH_COMMAND], layout.c, STEP);
}

/// Control, Command and Q, which locks the screen.
pub fn lock(layout: Layout) {
    chord(&[WITH_CONTROL, WITH_COMMAND], layout.q, STEP);
}

/// Whether no key is down that would change what a paste means.
pub fn all_up() -> bool {
    let state = CGEventSourceStateID::HIDSystemState;
    let modifiers = CGEventFlags::MaskCommand
        | CGEventFlags::MaskAlternate
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskShift;
    !CGEventSource::flags_state(state).intersects(modifiers)
        && ![SPACE, RETURN]
            .iter()
            .any(|code| CGEventSource::key_state(state, *code))
}

/// Lets go of the keys that this module presses, if they count as down. A test that
/// ends between two key events leaves them like that.
pub fn release() {
    for code in [COMMAND, OPTION, CONTROL, SPACE, RETURN, DELETE, RIGHT] {
        if CGEventSource::key_state(CGEventSourceStateID::HIDSystemState, code) {
            post(code, false, CGEventFlags::empty());
        }
    }
}

/// Where the pointer is, in points from the top left of the main screen.
pub fn pointer() -> (f64, f64) {
    let point = CGEvent::location(CGEvent::new(None).as_deref());
    (point.x, point.y)
}

fn mouse(kind: CGEventType, (x, y): (f64, f64)) {
    let point = CGPoint { x, y };
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = CGEvent::new_mouse_event(source.as_deref(), kind, point, CGMouseButton::Left);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    sleep(Duration::from_millis(15));
}

pub fn move_pointer(to: (f64, f64)) {
    mouse(CGEventType::MouseMoved, to);
}

pub fn click(at: (f64, f64)) {
    move_pointer(at);
    mouse(CGEventType::LeftMouseDown, at);
    mouse(CGEventType::LeftMouseUp, at);
}
