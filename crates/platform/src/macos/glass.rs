//! What a window stands on.

use std::cell::Cell;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObjectProtocol};
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceName, NSAppearanceNameAqua,
    NSAppearanceNameDarkAqua, NSAutoresizingMaskOptions, NSColor, NSGlassEffectView,
    NSGlassEffectViewStyle, NSView, NSWindow, NSWindowOcclusionState, NSWindowOrderingMode,
};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSTimer};
use sneck_contracts::capability::{Answer, CapabilityError, Material, Theme};

use super::{find, main_thread};
use crate::glass::{RADIUS, WindowHandle};

/// Looks the class up by name. Before macOS 26 it is not there, and using the type
/// `NSGlassEffectView` would end the program.
fn glass_class() -> Option<&'static AnyClass> {
    AnyClass::get(c"NSGlassEffectView")
}

/// Tauri makes a page clear with a key of WebKit that is not documented, and does
/// not ask whether it is there. Without it, WebKit would end the program.
pub fn can_draw() -> bool {
    let page = AnyClass::get(c"WKWebViewConfiguration");
    glass_class().is_some() && page.is_some_and(|page| page.responds_to(sel!(_setDrawsBackground:)))
}

/// Whichever way it changes, the window is never without a ground: the old one
/// goes after the new one is there.
pub fn set(window: &NSWindow, material: Material, theme: Theme) -> Answer<()> {
    let content = window
        .contentView()
        .ok_or_else(|| CapabilityError::failed("The window has no content"))?;
    let old = glass_in(&content);
    match material {
        Material::Glass => {
            if !can_draw() {
                return Err(CapabilityError::Unsupported(
                    "This macOS has no glass".to_owned(),
                ));
            }
            // Every opening comes here. Setting all of it again would make the system
            // work on a glass that is already right.
            let same = window
                .appearance()
                .is_some_and(|now| now.name().isEqualToString(name(theme)));
            if same && old.is_some() && !window.isOpaque() {
                return Ok(());
            }
            // The glass and the page have to agree about light and dark, also when
            // the person chose another theme for Sneck than for the system.
            window.setAppearance(NSAppearance::appearanceNamed(name(theme)).as_deref());
            if old.is_none() {
                add(&content);
            }
            window.setBackgroundColor(Some(&NSColor::clearColor()));
            window.setOpaque(false);
        }
        // What a window of AppKit is from the start.
        Material::Solid => {
            window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
            window.setOpaque(true);
            window.setAppearance(None);
            if let Some(old) = old {
                old.removeFromSuperview();
            }
        }
    }
    window.invalidateShadow();
    Ok(())
}

pub fn name(theme: Theme) -> &'static NSAppearanceName {
    // SAFETY: Both are constants that AppKit has had since macOS 10.14, and they
    // never change.
    unsafe {
        match theme {
            Theme::Light => NSAppearanceNameAqua,
            Theme::Dark => NSAppearanceNameDarkAqua,
        }
    }
}

fn glass_in(content: &NSView) -> Option<Retained<NSView>> {
    let class = glass_class()?;
    content
        .subviews()
        .iter()
        .find(|view| view.isKindOfClass(class))
}

/// Puts the glass beside the web view and below it. Apple advises to put the
/// content into the glass, but taking the web view out of its place and back
/// again at every change is a risk without a difference that anybody sees.
fn add(content: &NSView) {
    let mtm = MainThreadMarker::from(content);
    let frame = content.bounds();
    let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), frame);
    glass.setStyle(NSGlassEffectViewStyle::Regular);
    // The strip is lower than two corners of the launcher.
    glass.setCornerRadius(RADIUS.min(frame.size.height / 2.0));
    glass.setClipsToBounds(true);
    glass.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    content.addSubview_positioned_relativeTo(&glass, NSWindowOrderingMode::Below, None);
}

/// AppKit draws a window at the end of a turn of the main loop, and a crash there
/// ends the program. A timer that still runs three times with the window on the
/// screen shows that this went well.
pub fn when_drawn(window: WindowHandle, call: Box<dyn FnOnce(bool) + Send>) {
    const EVERY: f64 = 0.1;
    const TIMES: u32 = 3;
    let call = Cell::new(Some(call));
    let seen = Cell::new(0);
    let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
        let window = main_thread().and_then(|mtm| find(mtm, window)).ok();
        let shown = window.filter(|window| window.isVisible());
        if let Some(window) = &shown {
            // Nothing is drawn while the screen sleeps or something covers it.
            if window
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible)
            {
                seen.set(seen.get() + 1);
            }
            if seen.get() < TIMES {
                return;
            }
        }
        // SAFETY: The timer passes itself, and it is alive while it calls.
        unsafe { timer.as_ref() }.invalidate();
        if let Some(call) = call.take() {
            call(shown.is_some());
        }
    });
    // SAFETY: What the block owns may go to another thread, and it runs only on the
    // main one, because the timer is added to nothing but the main loop.
    let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(EVERY, true, &block) };
    // SAFETY: The timer is new and in no other loop. The mode is a constant.
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
}
