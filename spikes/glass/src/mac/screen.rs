//! A second screen with two pixels for each point. The Macs of GitHub have only a
//! coarse one. macOS can make up a screen, but only with classes that are not
//! documented, which this program looks up by name. The screen is there for as long
//! as this process runs.

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::ptr;
use std::thread::sleep;
use std::time::Duration;

use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2_core_foundation::{CGPoint, CGSize};
use objc2_core_graphics::{
    CGBeginDisplayConfiguration, CGCompleteDisplayConfiguration, CGConfigureDisplayOrigin,
    CGConfigureOption, CGDisplayBounds, CGDisplayMode, CGError, CGGetActiveDisplayList,
    CGMainDisplayID, CGWarpMouseCursorPosition,
};
use objc2_foundation::{NSArray, NSObject, ns_string};
use serde_json::{Value, json};

use super::Problem;
use super::access;

/// Like a small MacBook: 1440 x 900 points with twice as many pixels each way.
const WIDE: u32 = 1440;
const HIGH: u32 = 900;

unsafe extern "C" {
    fn dispatch_get_global_queue(kind: isize, flags: usize) -> *mut AnyObject;
}

/// Makes the screen, says so in the file, and stays until somebody ends it.
pub fn main(file: &Path) -> ExitCode {
    let made = make();
    let said = match &made {
        Ok((_, facts)) => facts.clone(),
        // A larger coarse one is better than nothing, and it also ends with us.
        Err(problem) => json!({
            "problem": problem.to_string(),
            "coarse mode instead": super::system::coarsen(),
        }),
    };
    println!("screen: {said:#}");
    if let Some(folder) = file.parent() {
        let _ = fs::create_dir_all(folder);
    }
    if let Err(problem) = fs::write(file, said.to_string()) {
        eprintln!("{}: {problem}", file.display());
        return ExitCode::FAILURE;
    }
    loop {
        sleep(Duration::from_secs(60));
    }
}

fn class(name: &std::ffi::CStr) -> Result<&'static AnyClass, Problem> {
    AnyClass::get(name).ok_or_else(|| format!("this macOS has no {name:?}").into())
}

/// All modes of a screen: points across and down, and pixels across.
fn modes(screen: u32) -> Vec<[usize; 3]> {
    super::system::modes(screen)
        .into_iter()
        .flat_map(|modes| modes.iter().collect::<Vec<_>>())
        .map(|mode| {
            [
                CGDisplayMode::width(Some(&mode)),
                CGDisplayMode::height(Some(&mode)),
                CGDisplayMode::pixel_width(Some(&mode)),
            ]
        })
        .collect()
}

fn make() -> Result<(Retained<NSObject>, Value), Problem> {
    let before = CGMainDisplayID();
    // SAFETY: The names and types are those that the classes have on macOS 11 and
    // later, as Chromium uses them in its tests. Each object is a new one, and the
    // screen keeps what it needs of them.
    let (screen, applied) = unsafe {
        let about: Retained<NSObject> = msg_send![class(c"CGVirtualDisplayDescriptor")?, new];
        let queue = dispatch_get_global_queue(0, 0);
        let () = msg_send![&about, setQueue: queue];
        let () = msg_send![&about, setName: ns_string!("Sharp screen for tests")];
        let () = msg_send![&about, setWhitePoint: CGPoint::new(0.3127, 0.3290)];
        let () = msg_send![&about, setRedPrimary: CGPoint::new(0.64, 0.33)];
        let () = msg_send![&about, setGreenPrimary: CGPoint::new(0.30, 0.60)];
        let () = msg_send![&about, setBluePrimary: CGPoint::new(0.15, 0.06)];
        let () = msg_send![&about, setMaxPixelsWide: WIDE * 2];
        let () = msg_send![&about, setMaxPixelsHigh: HIGH * 2];
        // 220 pixels for each inch.
        let () = msg_send![&about, setSizeInMillimeters: CGSize::new(332.0, 208.0)];
        let () = msg_send![&about, setVendorID: 505_u32];
        let () = msg_send![&about, setProductID: 1_u32];
        let () = msg_send![&about, setSerialNum: 1_u32];

        let made: Allocated<NSObject> = msg_send![class(c"CGVirtualDisplay")?, alloc];
        let screen: Option<Retained<NSObject>> = msg_send![made, initWithDescriptor: &*about];
        let screen = screen.ok_or("macOS made no screen")?;

        let kind = class(c"CGVirtualDisplayMode")?;
        let mode = |wide: u32, high: u32| -> Option<Retained<NSObject>> {
            let made: Allocated<NSObject> = msg_send![kind, alloc];
            msg_send![made, initWithWidth: wide, height: high, refreshRate: 60.0_f64]
        };
        let modes: Vec<_> = [mode(WIDE * 2, HIGH * 2), mode(WIDE, HIGH)]
            .into_iter()
            .flatten()
            .collect();
        let settings: Retained<NSObject> = msg_send![class(c"CGVirtualDisplaySettings")?, new];
        let () = msg_send![&settings, setHiDPI: 1_u32];
        let () = msg_send![&settings, setModes: &*NSArray::from_retained_slice(&modes)];
        let applied: bool = msg_send![&screen, applySettings: &*settings];
        (screen, applied)
    };
    // SAFETY: A plain number.
    let id: u32 = unsafe { msg_send![&screen, displayID] };
    if !applied || id == 0 {
        return Err(format!("the screen {id} took no settings").into());
    }
    sleep(Duration::from_secs(3));
    let offered = modes(id);
    let sharp = super::system::set_mode(id, WIDE as usize, |wide, pixels| pixels == 2 * wide);
    sleep(Duration::from_secs(2));
    let first = lead(id, before);
    sleep(Duration::from_secs(3));
    let middle = CGDisplayBounds(id);
    CGWarpMouseCursorPosition(CGPoint::new(
        middle.origin.x + 2.0,
        middle.origin.y + middle.size.height - 2.0,
    ));
    let facts = json!({
        "screen": id,
        "modes": offered,
        "two pixels per point": sharp,
        "is the first one": first,
        "main screen now": CGMainDisplayID(),
        "place": access::points(CGDisplayBounds(id)),
        "screen before": before,
        "place of the one before": access::points(CGDisplayBounds(before)),
        "all": all(),
    });
    Ok((screen, facts))
}

fn all() -> Vec<u32> {
    let (mut screens, mut count) = ([0_u32; 8], 0_u32);
    // SAFETY: There is room for eight.
    let done = unsafe { CGGetActiveDisplayList(8, screens.as_mut_ptr(), &mut count) };
    if done == CGError::Success {
        screens[..count.min(8) as usize].to_vec()
    } else {
        Vec::new()
    }
}

/// Gives the new screen the menu bar and puts the old one to the right of it.
fn lead(new: u32, old: u32) -> bool {
    let mut change = ptr::null_mut();
    // SAFETY: The usual order of these calls, with a place for the change.
    unsafe {
        CGBeginDisplayConfiguration(&mut change) == CGError::Success
            && CGConfigureDisplayOrigin(change, new, 0, 0) == CGError::Success
            && CGConfigureDisplayOrigin(change, old, WIDE as i32, 0) == CGError::Success
            && CGCompleteDisplayConfiguration(change, CGConfigureOption::ForSession)
                == CGError::Success
    }
}
