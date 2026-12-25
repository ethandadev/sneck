//! What the system says about itself and about a window, and how to change its
//! settings. Changing them is only for machines that nobody sits at.

use std::ffi::{CStr, c_void};
use std::process::Command;
use std::ptr::NonNull;
use std::thread::sleep;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject, NSObjectProtocol};
use objc2::{ClassType, MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSAppKitVersionNumber, NSAppearanceCustomization, NSApplication, NSPanel, NSScreen, NSWindow,
    NSWorkspace,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGDisplayCopyAllDisplayModes, CGDisplayMode, CGDisplaySetDisplayMode, CGError, CGMainDisplayID,
    kCGDisplayShowDuplicateLowResolutionModes,
};
use objc2_foundation::{NSBundle, NSProcessInfo, NSString, ns_string};
use objc2_web_kit::WKWebView;
use serde_json::{Value, json};

use super::picture::AROUND;

/// The window with that number.
pub fn window(_: MainThreadMarker, number: usize) -> Retained<NSWindow> {
    let pointer = NonNull::new(number as *mut NSWindow).expect("the window was made");
    // SAFETY: The test asks for no window after it has closed it, and the marker
    // shows that this is the main thread.
    unsafe { Retained::retain(pointer.as_ptr()) }.expect("the window is still there")
}

pub fn describe(mtm: MainThreadMarker) -> Value {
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
        "reduce transparency": workspace.accessibilityDisplayShouldReduceTransparency(),
        "increase contrast": workspace.accessibilityDisplayShouldIncreaseContrast(),
        "screen": screen.map(|screen| {
            let size = screen.frame().size;
            json!([size.width, size.height, screen.backingScaleFactor()])
        }),
    })
}

/// Which class the window has, and how much memory it and the class of a panel
/// need.
pub fn classes(window: &NSWindow) -> Value {
    let of = |class: &AnyClass| {
        let own: Vec<_> = class
            .instance_variables()
            .iter()
            .map(|one| one.name().to_string_lossy().into_owned())
            .collect();
        json!([class.name().to_string_lossy(), class.instance_size(), own])
    };
    // SAFETY: The window is an object of its own on the heap.
    let room = unsafe { libc::malloc_size(std::ptr::from_ref(window).cast::<c_void>()) };
    json!({
        "window": of(window.class()),
        "NSWindow": of(NSWindow::class())[1],
        "NSPanel": of(NSPanel::class()),
        "bytes that the system gave the window": room,
    })
}

/// Who observes the window: with its page, and while the page is taken out.
/// Somebody who is still there without it is not WebKit.
pub fn observers(window: &NSWindow) -> Value {
    let now = |window: &NSWindow| {
        // SAFETY: A property that every object has. It is nothing or an object of
        // Foundation, and it is only read before anything can change it.
        let all = unsafe {
            let all: *mut c_void = msg_send![window, observationInfo];
            all.cast::<NSObject>().as_ref()
        };
        let all = all.and_then(|all| all.description().downcast::<NSString>().ok());
        json!({
            "class": window.class().name().to_string_lossy(),
            "observers": all.map(|all| {
                all.to_string().lines().map(|line| line.trim().to_owned()).collect::<Vec<_>>()
            }),
        })
    };
    let with = now(window);
    let content = window.contentView();
    window.setContentView(None);
    let without = now(window);
    window.setContentView(content.as_deref());
    json!({ "with the page": with, "without the page": without })
}

/// What a window really is.
pub fn facts(mtm: MainThreadMarker, window: &NSWindow) -> Value {
    let content = window.contentView();
    let views: Vec<_> = content
        .iter()
        .flat_map(|content| content.subviews())
        .map(|view| {
            let size = view.frame().size;
            json!([
                view.class().name().to_string_lossy(),
                size.width,
                size.height
            ])
        })
        .collect();
    json!({
        "visible": window.isVisible(),
        "key": window.isKeyWindow(),
        "on this space": window.isOnActiveSpace(),
        "Sneck says it is active": NSApplication::sharedApplication(mtm).isActive(),
        "class": window.class().name().to_string_lossy(),
        "opaque": window.isOpaque(),
        "color": format!("{:?}", window.backgroundColor()),
        "appearance": window.appearance().map(|one| one.name().to_string()),
        "shadow": window.hasShadow(),
        "style": window.styleMask().bits(),
        "level": window.level(),
        "views": views,
    })
}

/// The window and a little around it, counted from the upper left corner of the
/// screen.
pub fn place(mtm: MainThreadMarker, window: &NSWindow) -> CGRect {
    let CGRect { origin, size } = window.frame();
    // AppKit counts from the lower left corner of the first screen.
    let high = NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |s| s.frame().size.height);
    let top = high - origin.y - size.height;
    CGRect::new(
        CGPoint::new(origin.x - AROUND, top - AROUND),
        CGSize::new(size.width + 2.0 * AROUND, size.height + 2.0 * AROUND),
    )
}

/// Tells the window server, as the product does, or takes it back.
pub fn set_prevents_activation(window: &NSWindow, prevents: bool) -> bool {
    let known = window.respondsToSelector(sel!(_setPreventsActivation:));
    if known {
        // SAFETY: The method is there. It takes one BOOL and gives nothing back.
        let () = unsafe { msg_send![window, _setPreventsActivation: prevents] };
    }
    known
}

/// A setting of the system, and the value it gets.
#[derive(Clone, Copy)]
pub enum Change {
    Transparency(bool),
    Contrast(bool),
    Dark(bool),
}

/// How a setting is changed. What the settings of the system do themselves cannot
/// be called from here, so these come as close as possible.
pub enum Way {
    /// A function of a framework that is not documented.
    Private {
        framework: &'static CStr,
        function: &'static CStr,
        value: bool,
    },
    /// The file of the setting, and a new start of the program that watches it.
    File { key: &'static str, value: bool },
}

impl Change {
    pub fn name(self) -> &'static str {
        match self {
            Self::Transparency(true) => "transparency-on",
            Self::Transparency(false) => "transparency-off",
            Self::Contrast(true) => "contrast-more",
            Self::Contrast(false) => "contrast-usual",
            Self::Dark(true) => "dark",
            Self::Dark(false) => "light",
        }
    }

    pub fn ways(self) -> Vec<Way> {
        const ACCESS: &CStr =
            c"/System/Library/PrivateFrameworks/UniversalAccess.framework/UniversalAccess";
        const SCREEN: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";
        let private = |framework, function, value| Way::Private {
            framework,
            function,
            value,
        };
        match self {
            Self::Transparency(on) => vec![
                private(ACCESS, c"UAReduceTransparencySetEnabled", !on),
                Way::File {
                    key: "reduceTransparency",
                    value: !on,
                },
            ],
            Self::Contrast(on) => vec![
                private(ACCESS, c"UAIncreaseContrastSetEnabled", on),
                Way::File {
                    key: "increaseContrast",
                    value: on,
                },
            ],
            Self::Dark(on) => vec![private(SCREEN, c"SLSSetAppearanceThemeLegacy", on)],
        }
    }
}

impl Way {
    pub fn name(&self) -> String {
        match self {
            Self::Private { function, .. } => function.to_string_lossy().into_owned(),
            Self::File { key, .. } => format!("defaults write {key}"),
        }
    }

    /// Whether the change was at least asked for.
    pub fn go(&self) -> bool {
        match *self {
            Self::Private {
                framework,
                function,
                value,
            } => {
                // SAFETY: A framework of the system, which stays loaded, and a look-up.
                let found = unsafe {
                    let framework = libc::dlopen(framework.as_ptr(), libc::RTLD_LAZY);
                    if framework.is_null() {
                        return false;
                    }
                    libc::dlsym(framework, function.as_ptr())
                };
                if found.is_null() {
                    return false;
                }
                // SAFETY: These functions take one bool and give nothing back.
                unsafe {
                    std::mem::transmute::<*mut c_void, unsafe extern "C" fn(bool)>(found)(value);
                }
                true
            }
            Self::File { key, value } => {
                let done = Command::new("/usr/bin/defaults")
                    .args(["write", "com.apple.universalaccess", key, "-bool"])
                    .arg(value.to_string())
                    .status();
                sleep(Duration::from_millis(300));
                let _ = Command::new("/usr/bin/killall")
                    .arg("universalaccessd")
                    .status();
                done.is_ok_and(|done| done.success())
            }
        }
    }
}

/// Everything that the main screen can be set to.
fn modes() -> Option<CFRetained<CFArray<CGDisplayMode>>> {
    // SAFETY: Two constants of the right types.
    let options = unsafe {
        CFDictionary::from_slices(
            &[kCGDisplayShowDuplicateLowResolutionModes],
            &[CFBoolean::new(true)],
        )
    };
    // SAFETY: The options have the types that the function asks for, and it gives
    // back a list of display modes.
    unsafe {
        CGDisplayCopyAllDisplayModes(CGMainDisplayID(), Some(options.as_opaque()))
            .map(|modes| CFRetained::cast_unchecked(modes))
    }
}

/// Shows two pixels per point, if the screen can. The system takes it back when
/// the program ends.
pub fn sharpen() -> Option<[usize; 2]> {
    set_mode(1280, |wide, pixels| pixels == 2 * wide)
}

/// Shows one pixel per point on a larger screen, as if the window moved to
/// another one.
pub fn coarsen() -> Option<[usize; 2]> {
    set_mode(1600, |wide, pixels| pixels == wide)
}

fn set_mode(wanted: usize, fits: impl Fn(usize, usize) -> bool) -> Option<[usize; 2]> {
    let mode = modes()?
        .iter()
        .filter(|mode| {
            let wide = CGDisplayMode::width(Some(mode));
            // The window and what shows around it have to fit.
            wide >= 960
                && CGDisplayMode::height(Some(mode)) >= 640
                && fits(wide, CGDisplayMode::pixel_width(Some(mode)))
        })
        .min_by_key(|mode| CGDisplayMode::width(Some(mode)).abs_diff(wanted))?;
    // SAFETY: The mode belongs to this screen.
    let done = unsafe { CGDisplaySetDisplayMode(CGMainDisplayID(), Some(&mode), None) };
    (done == CGError::Success).then(|| {
        [
            CGDisplayMode::width(Some(&mode)),
            CGDisplayMode::height(Some(&mode)),
        ]
    })
}
