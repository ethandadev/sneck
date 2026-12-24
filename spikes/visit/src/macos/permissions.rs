//! The two permissions the visit needs: control of the keyboard and mouse, which
//! macOS calls Accessibility, and asking Finder something, called Automation.

use objc2::msg_send;
use objc2_application_services::{
    AXIsProcessTrusted, AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{CFBoolean, CFDictionary};
use objc2_core_services::{AEDesc, AEDeterminePermissionToAutomateTarget, typeWildCard};
use objc2_foundation::{NSAppleEventDescriptor, ns_string};

pub const ACCESSIBILITY_SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/// Asks nothing.
pub fn accessibility() -> bool {
    // SAFETY: it takes nothing and only answers.
    unsafe { AXIsProcessTrusted() }
}

/// macOS shows its own window about Accessibility if it is not allowed yet.
pub fn ask_for_accessibility() {
    // SAFETY: a constant of the system, and a dictionary of the documented form.
    unsafe {
        let options =
            CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()));
    }
}

/// What macOS says about asking Finder something. 0 means that Sneck may. With `ask`,
/// macOS may show its question and this waits for the answer, so do not call it on
/// the main thread.
pub fn finder(ask: bool) -> i32 {
    let finder =
        NSAppleEventDescriptor::descriptorWithBundleIdentifier(ns_string!("com.apple.finder"));
    // SAFETY: the method takes nothing and returns the description inside
    // `finder`, which outlives this block.
    unsafe {
        let target: *const AEDesc = msg_send![&finder, aeDesc];
        AEDeterminePermissionToAutomateTarget(target, typeWildCard, typeWildCard, ask)
    }
}
