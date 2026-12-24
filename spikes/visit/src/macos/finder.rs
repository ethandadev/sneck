//! Asks Finder something harmless. That needs the Automation permission.

use objc2::{AnyThread, MainThreadMarker};
use objc2_foundation::{NSAppleScript, ns_string};

/// Whether Finder said how many of its windows are open. The number is not used.
/// Call it on the main thread, and only after `permissions::finder` said yes,
/// because macOS would ask the owner otherwise.
pub fn answers() -> bool {
    // The class works only there.
    if MainThreadMarker::new().is_none() {
        return false;
    }
    let question = ns_string!(
        "with timeout of 10 seconds
            tell application id \"com.apple.finder\" to count windows
        end timeout"
    );
    let Some(script) = NSAppleScript::initWithSource(NSAppleScript::alloc(), question) else {
        return false;
    };
    let mut error = None;
    // SAFETY: the dictionary has the documented type.
    unsafe { script.executeAndReturnError(Some(&mut error)) };
    error.is_none()
}
