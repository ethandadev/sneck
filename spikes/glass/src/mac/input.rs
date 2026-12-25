//! Real keys and clicks, sent the way the keyboard and the mouse do it.

use std::thread::sleep;
use std::time::Duration;

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton,
    CGPreflightPostEventAccess, CGScrollEventUnit,
};

/// The numbers that the keys have on every Mac keyboard.
#[derive(Clone, Copy)]
pub enum Key {
    A = 0x00,
    B = 0x0B,
    C = 0x08,
    X = 0x07,
    Escape = 0x35,
}

/// The system lets this program send them.
pub fn is_allowed() -> bool {
    CGPreflightPostEventAccess()
}

pub fn press(key: Key) {
    strike(key as u16, CGEventFlags::empty());
    sleep(Duration::from_millis(400));
}

/// One key, down and up, while others are held.
fn strike(key: u16, held: CGEventFlags) {
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, key, down);
        CGEvent::set_flags(event.as_deref(), held);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        sleep(Duration::from_millis(30));
    }
}

/// The key that writes each letter on an American keyboard, in the order of
/// `LETTERS`.
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz0123456789 -=[]\\;',./`";
const KEYS: [u16; 48] = [
    0x00, 0x0B, 0x08, 0x02, 0x0E, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2E, 0x2D, 0x1F, 0x23,
    0x0C, 0x0F, 0x01, 0x11, 0x20, 0x09, 0x0D, 0x07, 0x10, 0x06, 0x1D, 0x12, 0x13, 0x14, 0x15, 0x17,
    0x16, 0x1A, 0x1C, 0x19, 0x31, 0x1B, 0x18, 0x21, 0x1E, 0x2A, 0x29, 0x27, 0x2B, 0x2F, 0x2C, 0x32,
];
const WITH_SHIFT: [(char, char); 8] = [
    (':', ';'),
    ('?', '/'),
    ('!', '1'),
    ('"', '\''),
    ('_', '-'),
    ('~', '`'),
    ('*', '8'),
    ('+', '='),
];

fn letter(wanted: char) -> Option<(u16, CGEventFlags)> {
    let shifted = WITH_SHIFT.iter().find(|(one, _)| *one == wanted);
    let small = shifted.map_or(wanted.to_ascii_lowercase(), |(_, key)| *key);
    let held = if shifted.is_some() || wanted.is_ascii_uppercase() {
        CGEventFlags::MaskShift
    } else {
        CGEventFlags::empty()
    };
    let at = LETTERS.chars().position(|one| one == small)?;
    Some((KEYS[at], held))
}

/// Types words. Letters that an American keyboard does not have are left out.
pub fn write(words: &str) {
    for (key, held) in words.chars().filter_map(letter) {
        strike(key, held);
        sleep(Duration::from_millis(30));
    }
    sleep(Duration::from_millis(400));
}

/// Presses keys together that are written like "Cmd+Shift+K" or "Down". It says
/// whether all of them are known.
pub fn chord(keys: &str) -> bool {
    let mut held = CGEventFlags::empty();
    let mut below = Vec::new();
    let mut last = None;
    for name in keys.split('+') {
        let (flag, key) = match name {
            "Cmd" => (CGEventFlags::MaskCommand, 0x37),
            "Shift" => (CGEventFlags::MaskShift, 0x38),
            "Option" => (CGEventFlags::MaskAlternate, 0x3A),
            "Ctrl" => (CGEventFlags::MaskControl, 0x3B),
            _ => {
                last = Some(name);
                continue;
            }
        };
        held |= flag;
        below.push(key);
    }
    let Some(last) = last else {
        return false;
    };
    // The arrows and their neighbors belong to a group of their own.
    let far = CGEventFlags::MaskSecondaryFn | CGEventFlags::MaskNumericPad;
    let (key, more) = match last {
        "Return" => (0x24, CGEventFlags::empty()),
        "Tab" => (0x30, CGEventFlags::empty()),
        "Space" => (0x31, CGEventFlags::empty()),
        "Backspace" => (0x33, CGEventFlags::empty()),
        "Esc" => (0x35, CGEventFlags::empty()),
        "Left" => (0x7B, far),
        "Right" => (0x7C, far),
        "Down" => (0x7D, far),
        "Up" => (0x7E, far),
        "Home" => (0x73, CGEventFlags::MaskSecondaryFn),
        "End" => (0x77, CGEventFlags::MaskSecondaryFn),
        "PageUp" => (0x74, CGEventFlags::MaskSecondaryFn),
        "PageDown" => (0x79, CGEventFlags::MaskSecondaryFn),
        "F6" => (0x61, CGEventFlags::MaskSecondaryFn),
        other => match other.chars().next().and_then(letter) {
            Some((key, more)) if other.chars().count() == 1 => {
                // "K" is the name of the key, not a capital letter.
                let named = other.chars().all(|one| one.is_ascii_alphabetic());
                (key, if named { CGEventFlags::empty() } else { more })
            }
            _ => return false,
        },
    };
    let turn = |keys: &[u16], down: bool| {
        for key in keys {
            let event = CGEvent::new_keyboard_event(None, *key, down);
            CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
            sleep(Duration::from_millis(20));
        }
    };
    turn(&below, true);
    strike(key, held | more);
    turn(&below, false);
    sleep(Duration::from_millis(300));
    true
}

fn mouse(kinds: &[CGEventType], place: CGPoint, button: CGMouseButton) {
    for kind in kinds {
        let event = CGEvent::new_mouse_event(None, *kind, place, button);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        sleep(Duration::from_millis(60));
    }
}

/// Clicks on a place, counted from the upper left corner of the screen.
pub fn click(place: CGPoint) {
    let kinds = [
        CGEventType::MouseMoved,
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
    ];
    mouse(&kinds, place, CGMouseButton::Left);
    sleep(Duration::from_millis(600));
}

/// The same with the other button, which opens the menu of a thing.
pub fn click_right(place: CGPoint) {
    mouse(&[CGEventType::MouseMoved], place, CGMouseButton::Left);
    let kinds = [CGEventType::RightMouseDown, CGEventType::RightMouseUp];
    mouse(&kinds, place, CGMouseButton::Right);
    sleep(Duration::from_millis(600));
}

/// Moves the pointer in two steps, because only a real movement counts.
pub fn point(place: CGPoint) {
    for away in [3.0, 0.0] {
        let place = CGPoint::new(place.x + away, place.y + away);
        mouse(&[CGEventType::MouseMoved], place, CGMouseButton::Left);
    }
    sleep(Duration::from_millis(300));
}

/// Turns the wheel. Below zero is down.
pub fn scroll(points: i32) {
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, points, 0, 0);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    sleep(Duration::from_millis(700));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_a_key() {
        assert_eq!(LETTERS.chars().count(), KEYS.len());
        assert_eq!(letter('W').map(|(key, _)| key), Some(0x0D));
        assert_eq!(letter('/').map(|(key, _)| key), Some(0x2C));
        assert!(letter('ä').is_none());
    }
}
