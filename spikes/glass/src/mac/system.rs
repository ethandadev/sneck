//! What the system says about itself.

use std::process::Command;

use objc2::runtime::AnyClass;
use objc2::{ClassType, MainThreadMarker, sel};
use objc2_app_kit::{NSAppKitVersionNumber, NSGlassEffectView, NSScreen, NSView, NSWorkspace};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained};
use objc2_core_graphics::{
    CGDisplayCopyAllDisplayModes, CGDisplayMode, CGDisplaySetDisplayMode, CGError, CGMainDisplayID,
    kCGDisplayShowDuplicateLowResolutionModes,
};
use objc2_foundation::{NSBundle, NSProcessInfo, NSString, ns_string};
use objc2_web_kit::WKWebView;
use serde_json::{Value, json};

pub fn describe(mtm: MainThreadMarker) -> Value {
    let glass = AnyClass::get(c"NSGlassEffectView");
    let workspace = NSWorkspace::sharedWorkspace();
    // SAFETY: A class that is loaded, because the windows are open.
    let webkit = unsafe { NSBundle::bundleForClass(WKWebView::class()) };
    let version = webkit
        .objectForInfoDictionaryKey(ns_string!("CFBundleVersion"))
        .and_then(|value| value.downcast::<NSString>().ok());
    let screen = NSScreen::mainScreen(mtm);
    json!({
        "macos": NSProcessInfo::processInfo().operatingSystemVersionString().to_string(),
        // SAFETY: AppKit sets this number when it loads and never again.
        "appkit": unsafe { NSAppKitVersionNumber },
        "webkit": version.map(|text| text.to_string()),
        "class NSGlassEffectView": glass.is_some(),
        "class NSGlassEffectContainerView": AnyClass::get(c"NSGlassEffectContainerView").is_some(),
        "glass can be interactive": glass
            .is_some_and(|_| NSGlassEffectView::class().responds_to(sel!(setEffectIsInteractive:))),
        "views have a corner configuration": NSView::class().responds_to(sel!(cornerConfiguration)),
        "reduce transparency": workspace.accessibilityDisplayShouldReduceTransparency(),
        "increase contrast": workspace.accessibilityDisplayShouldIncreaseContrast(),
        "screen": screen.map(|screen| {
            let size = screen.frame().size;
            json!({
                "points": [size.width, size.height],
                "pixels per point": screen.backingScaleFactor(),
                "color space": screen.colorSpace()
                    .and_then(|space| space.localizedName())
                    .map(|name| name.to_string()),
                "brighter than white": screen.maximumPotentialExtendedDynamicRangeColorComponentValue(),
            })
        }),
        "graphics": lines(
            Command::new("/usr/sbin/system_profiler")
                .args(["-detailLevel", "mini", "SPDisplaysDataType"]),
            &["Chipset Model", "Type", "Total Number of Cores", "Metal", "Resolution", "UI Looks"],
        ),
    })
}

/// What the graphics processor says about its work, if it says anything.
pub fn graphics_load() -> Vec<String> {
    lines(
        Command::new("/usr/sbin/ioreg").args(["-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"]),
        &["\"IOClass\"", "\"PerformanceStatistics\""],
    )
}

fn lines(command: &mut Command, wanted: &[&str]) -> Vec<String> {
    let Ok(output) = command.output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.trim_matches([' ', '|', '+', '-', 'o']).to_owned())
        .filter(|line| wanted.iter().any(|start| line.starts_with(start)))
        .collect()
}

/// Shows two pixels per point, if the screen can. The system takes it back when
/// the program ends. Only for machines that nobody sits at.
pub fn sharpen() -> Option<[usize; 2]> {
    let screen = CGMainDisplayID();
    // SAFETY: Two constants of the right types.
    let options = unsafe {
        CFDictionary::from_slices(
            &[kCGDisplayShowDuplicateLowResolutionModes],
            &[CFBoolean::new(true)],
        )
    };
    // SAFETY: The options have the types that the function asks for, and it gives
    // back a list of display modes.
    let modes = unsafe {
        CFRetained::cast_unchecked::<CFArray<CGDisplayMode>>(CGDisplayCopyAllDisplayModes(
            screen,
            Some(options.as_opaque()),
        )?)
    };
    let mode = modes
        .iter()
        .filter(|mode| {
            let wide = CGDisplayMode::width(Some(mode));
            wide >= 1024 && CGDisplayMode::pixel_width(Some(mode)) == 2 * wide
        })
        .min_by_key(|mode| CGDisplayMode::width(Some(mode)).abs_diff(1280))?;
    // SAFETY: The mode belongs to this screen.
    let done = unsafe { CGDisplaySetDisplayMode(screen, Some(&mode), None) };
    (done == CGError::Success).then(|| {
        [
            CGDisplayMode::width(Some(&mode)),
            CGDisplayMode::height(Some(&mode)),
        ]
    })
}
