//! What only macOS has.

mod appearance;
mod glass;
mod panel;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSWindow, NSWorkspace};
use objc2_foundation::NSProcessInfo;
use sneck_contracts::capability::{Answer, CapabilityError, Material, Theme};
use sneck_contracts::system::System;

use crate::glass::{Native, WindowHandle};

pub use appearance::MacAppearance;
pub(crate) use glass::can_draw as can_draw_glass;

/// For example 26 and 5.
pub fn version() -> (u32, u32) {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    (
        version.majorVersion.try_into().unwrap_or(0),
        version.minorVersion.try_into().unwrap_or(0),
    )
}

pub(crate) struct Mac;

impl Native for Mac {
    fn system(&self) -> (System, (u32, u32)) {
        (System::Macos, version())
    }

    fn has_glass(&self) -> bool {
        let workspace = NSWorkspace::sharedWorkspace();
        glass::can_draw()
            && !workspace.accessibilityDisplayShouldReduceTransparency()
            && !workspace.accessibilityDisplayShouldIncreaseContrast()
    }

    fn is_shown(&self, window: WindowHandle) -> Answer<bool> {
        Ok(find(main_thread()?, window)?.isVisible())
    }

    fn make_panel(&self, window: WindowHandle) -> Answer<()> {
        panel::make(&*find(main_thread()?, window)?)
    }

    fn set_ground(&self, window: WindowHandle, material: Material, theme: Theme) -> Answer<()> {
        let window = find(main_thread()?, window)?;
        panel::keep(&window);
        glass::set(&window, material, theme)
    }

    fn show(&self, window: WindowHandle) -> Answer<()> {
        let mtm = main_thread()?;
        panel::show(mtm, &*find(mtm, window)?);
        Ok(())
    }

    fn hide(&self, window: WindowHandle) -> Answer<()> {
        let mtm = main_thread()?;
        panel::hide(mtm, &*find(mtm, window)?);
        Ok(())
    }

    fn when_drawn(&self, window: WindowHandle, call: Box<dyn FnOnce(bool) + Send>) {
        glass::when_drawn(window, call);
    }
}

fn main_thread() -> Answer<MainThreadMarker> {
    MainThreadMarker::new()
        .ok_or_else(|| CapabilityError::failed("Windows belong to the main thread"))
}

fn find(mtm: MainThreadMarker, window: WindowHandle) -> Answer<Retained<NSWindow>> {
    NSApplication::sharedApplication(mtm)
        .windows()
        .iter()
        .find(|there| window.is(Retained::as_ptr(there).cast()))
        .ok_or_else(|| CapabilityError::failed("The window is no longer there"))
}
