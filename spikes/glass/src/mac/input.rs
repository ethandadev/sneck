//! Real keys and clicks, sent the way the keyboard and the mouse do it.

use std::thread::sleep;
use std::time::Duration;

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventTapLocation, CGEventType, CGMouseButton, CGPreflightPostEventAccess,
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
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, key as u16, down);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        sleep(Duration::from_millis(30));
    }
    sleep(Duration::from_millis(400));
}

/// Clicks on a place, counted from the upper left corner of the screen.
pub fn click(place: CGPoint) {
    for kind in [
        CGEventType::MouseMoved,
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
    ] {
        let event = CGEvent::new_mouse_event(None, kind, place, CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        sleep(Duration::from_millis(60));
    }
    sleep(Duration::from_millis(600));
}
