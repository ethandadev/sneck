//! Locks the screen. macOS has no public function for it.

use std::ffi::{CStr, c_int};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_graphics::CGSessionCopyCurrentDictionary;

use super::keys::{self, Layout};

const FRAMEWORK: &CStr =
    c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login";

type LockNow = unsafe extern "C" fn() -> c_int;

/// The function that the lock command in the Apple menu uses, if this macOS has
/// it. Looking it up locks nothing.
fn lock_now() -> Option<LockNow> {
    // SAFETY: both names end with a zero byte. The function takes nothing and
    // returns a number, and the framework is never unloaded.
    unsafe {
        let framework = libc::dlopen(FRAMEWORK.as_ptr(), libc::RTLD_LAZY);
        if framework.is_null() {
            return None;
        }
        let found = libc::dlsym(framework, c"SACLockScreenImmediate".as_ptr());
        (!found.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, LockNow>(found))
    }
}

pub fn has_function() -> bool {
    lock_now().is_some()
}

pub fn is_locked() -> bool {
    let Some(session) = CGSessionCopyCurrentDictionary() else {
        return false;
    };
    // SAFETY: the function documents a dictionary with string keys.
    let session: CFRetained<CFDictionary<CFString, CFType>> =
        unsafe { CFRetained::cast_unchecked(session) };
    session
        .get(&CFString::from_static_str("CGSSessionScreenIsLocked"))
        .and_then(|locked| locked.downcast::<CFBoolean>().ok())
        .is_some_and(|locked| locked.as_bool())
}

fn locked_soon() -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if is_locked() {
            return true;
        }
        sleep(Duration::from_millis(50));
    }
    false
}

/// Tries one way after the other and returns the first that locked the screen.
pub fn lock(layout: Layout) -> Option<&'static str> {
    if let Some(lock_now) = lock_now() {
        // SAFETY: see `lock_now`.
        unsafe { lock_now() };
        if locked_soon() {
            return Some("function");
        }
    }
    keys::lock(layout);
    if locked_soon() {
        return Some("keys");
    }
    let slept = Command::new("/usr/bin/pmset")
        .arg("displaysleepnow")
        .status();
    if slept.is_ok_and(|status| status.success()) && locked_soon() {
        return Some("display sleep");
    }
    None
}
