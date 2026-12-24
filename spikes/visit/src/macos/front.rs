//! Which window is in front or at a place of the screen. It reads numbers only,
//! never a title, so it needs no permission to record the screen.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSRunningApplication, NSWindow, NSWorkspace};
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowLayer,
    kCGWindowNumber, kCGWindowOwnerPID,
};
use objc2_foundation::NSPoint;
use std::ptr::NonNull;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Front {
    pub process: u32,
    window: i64,
}

fn number(window: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<i64> {
    window.get(key)?.downcast_ref::<CFNumber>()?.as_i64()
}

/// The app in front and its frontmost normal window. Call it on the
/// main thread, where macOS keeps this up to date.
pub fn front() -> Option<Front> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let process = app.processIdentifier();
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID)?;
    // SAFETY: the function documents an array of dictionaries with string keys.
    let windows = unsafe {
        CFRetained::cast_unchecked::<objc2_core_foundation::CFArray<CFDictionary<CFString, CFType>>>(
            windows,
        )
    };
    // The list goes from front to back. Layer 0 holds normal windows.
    let window = windows.iter().find_map(|window| {
        // SAFETY: these three are constants of the system.
        let (owner, layer, id) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowNumber) };
        let matches =
            number(&window, owner) == Some(process.into()) && number(&window, layer) == Some(0);
        matches.then(|| number(&window, id)).flatten()
    })?;
    Some(Front {
        process: u32::try_from(process).ok()?,
        window,
    })
}

/// Whether a click at a place of the screen would reach a window of our own. The
/// numbers are points from the top left of the main screen. Call it on the main
/// thread.
pub fn is_ours_at((x, y): (f64, f64)) -> bool {
    let (Some(main), Some(height)) = (MainThreadMarker::new(), super::system::main_screen_height())
    else {
        return false;
    };
    let point = NSPoint { x, y: height - y };
    let window = NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(point, 0, main);
    NSApplication::sharedApplication(main)
        .windowWithWindowNumber(window)
        .is_some()
}

fn attribute(element: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut value: *const CFType = std::ptr::null();
    // SAFETY: `value` is a valid place for the result, which we then own.
    unsafe {
        element.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut value));
        NonNull::new(value.cast_mut()).map(|value| CFRetained::from_raw(value))
    }
}

impl Front {
    /// Whether this app gets the keys. A panel of another app can take them while this
    /// one stays in front. None if macOS does not say. It needs the Accessibility
    /// permission.
    pub fn has_keyboard(self) -> Option<bool> {
        /// In seconds, for an app that does not answer.
        const PATIENCE: f32 = 0.5;
        // SAFETY: it takes nothing.
        let system = unsafe { AXUIElement::new_system_wide() };
        // SAFETY: a positive number of seconds is allowed.
        unsafe { system.set_messaging_timeout(PATIENCE) };
        let focused = attribute(&system, "AXFocusedApplication")?
            .downcast::<AXUIElement>()
            .ok()?;
        let mut process = 0;
        // SAFETY: `process` is a valid place for the answer.
        let read = unsafe { focused.pid(NonNull::from(&mut process)) };
        (read == AXError::Success).then(|| u32::try_from(process) == Ok(self.process))
    }

    /// Needs the Accessibility permission. Without it the answer is no.
    pub fn is_full_screen(self) -> bool {
        let Ok(process) = i32::try_from(self.process) else {
            return false;
        };
        // SAFETY: any process number is allowed.
        let app = unsafe { AXUIElement::new_application(process) };
        attribute(&app, "AXFocusedWindow")
            .and_then(|window| window.downcast::<AXUIElement>().ok())
            .and_then(|window| attribute(&window, "AXFullScreen"))
            .and_then(|value| value.downcast::<CFBoolean>().ok())
            .is_some_and(|full| full.as_bool())
    }

    /// Whether the app is built with Electron. None if its files cannot be seen.
    pub fn is_electron(self) -> Option<bool> {
        let process = i32::try_from(self.process).ok()?;
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(process)?;
        let folder = app.bundleURL()?.path()?.to_string();
        let framework = "Contents/Frameworks/Electron Framework.framework";
        Some(std::path::Path::new(&folder).join(framework).exists())
    }
}
