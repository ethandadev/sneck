//! Says what the system throws. Rust cannot catch an exception of Objective-C, so
//! it ends the program without a word about the reason.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use objc2::ffi::objc_setExceptionPreprocessor;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSException, NSThread};

type Look = unsafe extern "C" fn(*mut AnyObject) -> *mut AnyObject;

/// What looked at exceptions before. It notes where they come from.
static BEFORE: OnceLock<Look> = OnceLock::new();

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// Some exceptions are caught by the system itself, and nobody would notice them.
pub fn how_many() -> usize {
    COUNT.load(Ordering::Relaxed)
}

pub fn say_it() {
    // SAFETY: The function has the right shape and never unwinds. The program has
    // just started, so nothing is thrown at this moment.
    let before = unsafe { objc_setExceptionPreprocessor(look) };
    let _ = BEFORE.set(before);
}

unsafe extern "C" fn look(thrown: *mut AnyObject) -> *mut AnyObject {
    // SAFETY: The runtime passes the object that is being thrown.
    let exception = unsafe { thrown.as_ref() }.and_then(|one| one.downcast_ref::<NSException>());
    COUNT.fetch_add(1, Ordering::Relaxed);
    if let Some(exception) = exception {
        let reason = exception.reason().map(|text| text.to_string());
        eprintln!(
            "thrown: {}: {}",
            exception.name(),
            reason.unwrap_or_default()
        );
        for place in NSThread::callStackSymbols().iter().take(24) {
            eprintln!("thrown:   {place}");
        }
    }
    match BEFORE.get() {
        // SAFETY: It gets what the runtime gave to this function.
        Some(before) => unsafe { before(thrown) },
        None => thrown,
    }
}
