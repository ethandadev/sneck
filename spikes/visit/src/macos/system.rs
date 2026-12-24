//! Facts about this Mac.

use std::ffi::CStr;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSScreen, NSWorkspace};
use objc2_foundation::{NSProcessInfo, NSString, NSURL};

use crate::outcome::Version;

pub fn version() -> Version {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    let (major, minor, patch) = (
        version.majorVersion,
        version.minorVersion,
        version.patchVersion,
    );
    Version::new(&format!("{major}.{minor}.{patch}"))
}

pub fn build() -> Version {
    let mut text = [0_u8; 32];
    let mut length = text.len();
    // SAFETY: the name ends with a zero byte, and `length` is the size of `text`.
    let failed = unsafe {
        libc::sysctlbyname(
            c"kern.osversion".as_ptr(),
            text.as_mut_ptr().cast(),
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    let text = CStr::from_bytes_until_nul(&text).unwrap_or_default();
    Version::new(if failed == 0 {
        text.to_str().unwrap_or_default()
    } else {
        ""
    })
}

/// How long the Mac has been awake since it started. Sleep does not count.
pub fn awake() -> Duration {
    Duration::from_secs_f64(NSProcessInfo::processInfo().systemUptime())
}

pub fn reduced_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// macOS counts from the bottom of the main screen in some places and from its top
/// in others. This is what lies between. Call it on the main thread.
pub fn main_screen_height() -> Option<f64> {
    let main = MainThreadMarker::new()?;
    // The first one is the main screen. `mainScreen` is the one with the keyboard.
    let first = NSScreen::screens(main).firstObject()?;
    Some(first.frame().size.height)
}

/// Opens an address or a file with the program the owner uses for it.
pub fn open(address: &str) -> bool {
    NSURL::URLWithString(&NSString::from_str(address))
        .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
}
