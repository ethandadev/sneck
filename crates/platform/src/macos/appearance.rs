//! What the system says about light and dark, motion, contrast and transparency.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{
    NSArray, NSCurrentLocaleDidChangeNotification, NSDateFormatter, NSDictionary,
    NSKeyValueChangeKey, NSKeyValueObservingOptions, NSLocale, NSNotification,
    NSNotificationCenter, NSObject, NSObjectNSKeyValueObserverRegistration, NSString,
    NSUserDefaults, ns_string,
};
use sneck_contracts::capability::{Answer, Appearance, Look, Material, Theme};

use super::glass::name;
use super::main_thread;

/// Reads the settings of the system again at every call. Asking at each opening
/// is needed, because the message about a change does not always come.
pub struct MacAppearance;

impl Appearance for MacAppearance {
    fn look(&self) -> Answer<Look> {
        let workspace = NSWorkspace::sharedWorkspace();
        Ok(Look {
            theme: theme(),
            // Not documented, but nothing else says it.
            scheduled: NSUserDefaults::standardUserDefaults()
                .boolForKey(ns_string!("AppleInterfaceStyleSwitchesAutomatically")),
            reduced_motion: workspace.accessibilityDisplayShouldReduceMotion(),
            more_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
            less_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
            clock_24: clock_24(),
            material: Material::Solid,
        })
    }

    /// Has to be called on the main thread, and calls back there.
    fn watch(&self, on_change: Box<dyn Fn(Look) + Send + Sync>) -> Answer<()> {
        let mtm = main_thread()?;
        let watcher = Watcher::new(on_change, self.look().ok());
        // SAFETY: The watcher has a method `changed:` that takes a notification. The
        // names are constants.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserver_selector_name_object(
                    &watcher,
                    sel!(changed:),
                    Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                    None,
                );
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &watcher,
                sel!(changed:),
                Some(NSCurrentLocaleDidChangeNotification),
                None,
            );
        }
        // SAFETY: The watcher has the method that every observer needs, uses no
        // context, and is never freed, so it need not be taken off again.
        unsafe {
            NSApplication::sharedApplication(mtm).addObserver_forKeyPath_options_context(
                &watcher,
                ns_string!("effectiveAppearance"),
                NSKeyValueObservingOptions::empty(),
                ptr::null_mut(),
            );
        }
        std::mem::forget(watcher);
        Ok(())
    }
}

fn theme() -> Theme {
    let dark = match MainThreadMarker::new() {
        Some(mtm) => {
            let names = [name(Theme::Light), name(Theme::Dark)];
            NSApplication::sharedApplication(mtm)
                .effectiveAppearance()
                .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&names))
                .is_some_and(|best| &*best == name(Theme::Dark))
        }
        // AppKit answers only on the main thread. This is what the switch in the
        // settings writes. It is not documented.
        None => NSUserDefaults::standardUserDefaults()
            .stringForKey(ns_string!("AppleInterfaceStyle"))
            .is_some_and(|style| &*style == ns_string!("Dark")),
    };
    if dark { Theme::Dark } else { Theme::Light }
}

/// `j` stands for the hour the way the person writes it. The answer has `H` or `k`
/// for the hours up to 24, and `h` or `K` for those up to 12.
fn clock_24() -> bool {
    let locale = NSLocale::currentLocale();
    NSDateFormatter::dateFormatFromTemplate_options_locale(ns_string!("j"), 0, Some(&locale))
        .is_some_and(|format| {
            format.containsString(ns_string!("H")) || format.containsString(ns_string!("k"))
        })
}

struct Watching {
    on_change: Box<dyn Fn(Look) + Send + Sync>,
    last: Cell<Option<Look>>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this one has no Drop.
    #[unsafe(super(NSObject))]
    #[name = "SneckAppearanceWatcher"]
    #[ivars = Watching]
    struct Watcher;

    impl Watcher {
        #[unsafe(method(changed:))]
        fn changed(&self, _notification: &NSNotification) {
            self.report();
        }

        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe(
            &self,
            _key: Option<&NSString>,
            _object: Option<&AnyObject>,
            _change: Option<&NSDictionary<NSKeyValueChangeKey, AnyObject>>,
            _context: *mut c_void,
        ) {
            self.report();
        }
    }
);

impl Watcher {
    fn new(on_change: Box<dyn Fn(Look) + Send + Sync>, last: Option<Look>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Watching {
            on_change,
            last: Cell::new(last),
        });
        // SAFETY: The usual `init` of NSObject.
        unsafe { msg_send![super(this), init] }
    }

    fn report(&self) {
        let Ok(look) = MacAppearance.look() else {
            return;
        };
        if self.ivars().last.replace(Some(look)) != Some(look) {
            (self.ivars().on_change)(look);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test runs on another thread than the main one.
    #[test]
    fn the_look_can_be_read_on_every_thread_but_watched_only_on_the_main_one() {
        assert_eq!(MacAppearance.look().unwrap().material, Material::Solid);
        MacAppearance.watch(Box::new(|_| {})).unwrap_err();
    }
}
