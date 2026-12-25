//! A window that has the keyboard while another app stays the active one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol};
use objc2::{ClassType, MainThreadMarker, define_class, ffi, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSFloatingWindowLevel, NSPanel, NSResponder,
    NSRunningApplication, NSView, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::NSObject;
use sneck_contracts::capability::{Answer, CapabilityError};

define_class!(
    // SAFETY: NSPanel may have subclasses, and this one adds no memory and no Drop.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = objc2::MainThreadOnly]
    #[name = "SneckPanel"]
    struct Panel;

    impl Panel {
        /// A window without a title bar refuses the keyboard otherwise.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }

        /// A panel closes itself or beeps when nobody takes Esc. Here the page
        /// decides what Esc does.
        #[unsafe(method(cancelOperation:))]
        fn cancel_operation(&self, _sender: Option<&AnyObject>) {}

        /// Tauri closes a window only to throw it away, and frees it right after.
        #[unsafe(method(close))]
        fn close(&self) {
            // SAFETY: The method of NSWindow. It takes nothing and gives nothing back.
            let () = unsafe { msg_send![super(self), close] };
            change_back(self);
        }
    }
);

define_class!(
    // SAFETY: Panel has no rules for subclasses, and this one adds no memory and no
    // Drop.
    #[unsafe(super(Panel, NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = objc2::MainThreadOnly]
    #[name = "SneckQuietPanel"]
    struct QuietPanel;

    impl QuietPanel {
        /// The person goes on typing in the app before, also after a click here.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            false
        }
    }
);

const STYLE: NSWindowStyleMask = NSWindowStyleMask::NonactivatingPanel;

/// Tauri can only make a plain window, so its class is changed afterwards. One that
/// was made with `focusable(false)` stays without the keyboard. Calling this again
/// does no harm.
pub fn make(window: &NSWindow) -> Answer<()> {
    if !is_panel(window) {
        let class = if window.canBecomeKeyWindow() {
            Panel::class()
        } else {
            QuietPanel::class()
        };
        change_class(window, class)?;
    }
    keep(window);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.setLevel(NSFloatingWindowLevel);
    // By default a panel hides when its app is not the active one, and every window
    // hides with its app.
    window.setHidesOnDeactivate(false);
    window.setCanHide(false);
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);
    Ok(())
}

fn is_panel(window: &NSWindow) -> bool {
    window.isKindOfClass(Panel::class())
}

fn change_class(window: &NSWindow, class: &AnyClass) -> Answer<()> {
    let pointer = ptr::from_ref(window);
    // SAFETY: The window is an object of its own on the heap.
    let room = unsafe { libc::malloc_size(pointer.cast::<c_void>()) };
    let fits = class.instance_size() <= room
        && [class, Panel::class(), NSPanel::class()]
            .iter()
            .all(|class| class.instance_variables().is_empty())
        && NSPanel::class().superclass() == Some(NSWindow::class());
    if !fits {
        return Err(CapabilityError::Unsupported(
            "This macOS cannot turn a window into a panel".to_owned(),
        ));
    }
    // Whoever observes a window is noted together with its class, and is not found
    // under another one. WebKit does it while its page is in the window, and starts
    // over when the page comes back.
    let content = window.contentView();
    let focus = window.firstResponder();
    window.setContentView(None);
    // SAFETY: The window comes from NSWindow, and so does the new class. What lies
    // between them adds no memory, which was checked right above. What Tauri keeps
    // in its own class stays where it is, in the same block of memory, and its class
    // needs no clean-up. This is the main thread, because the window can be on no
    // other.
    let old = unsafe { ffi::object_setClass(pointer.cast_mut().cast(), class) };
    // SAFETY: The class of an object that is there, and classes stay for ever.
    if let Some(old) = unsafe { old.as_ref() } {
        CLASSES.with_borrow_mut(|all| all.insert(pointer as usize, old));
    }
    window.setContentView(content.as_deref());
    window.setStyleMask(STYLE);
    window.makeFirstResponder(focus.as_deref());
    Ok(())
}

thread_local! {
    /// The class that each panel had before.
    static CLASSES: RefCell<HashMap<usize, &'static AnyClass>> = RefCell::default();
}

/// AppKit observes every window itself, from its start until it is freed. It looks
/// for that under the old class and throws if it finds another one. macOS 26 then
/// leaves the rest of the clean-up out, and macOS 27 ends the program.
fn change_back(window: &NSWindow) {
    let pointer = ptr::from_ref(window);
    let Some(old) = CLASSES.with_borrow_mut(|all| all.remove(&(pointer as usize))) else {
        return;
    };
    // The page and the glass observe the window as well, but under the new class.
    window.setContentView(None);
    // SAFETY: The window was made with this class, and `change_class` has left the
    // memory of it as it was. This is the main thread, as there.
    unsafe { ffi::object_setClass(pointer.cast_mut().cast(), old) };
}

/// Some functions of Tauri, such as the one that makes a window resizable, put
/// the style of a plain window back. This comes before the glass, because a change
/// of the style may take the glass away.
pub fn keep(window: &NSWindow) {
    if !is_panel(window) {
        return;
    }
    if window.styleMask() != STYLE {
        let focus = window.firstResponder();
        window.setStyleMask(STYLE);
        window.makeFirstResponder(focus.as_deref());
    }
    // AppKit tells the window server only while it makes a panel that a click must
    // not make the app active. For a later change it has just this undocumented
    // method.
    if window.respondsToSelector(sel!(_setPreventsActivation:)) {
        // SAFETY: The method is there. It takes one BOOL and gives nothing back.
        let () = unsafe { msg_send![window, _setPreventsActivation: true] };
    }
}

thread_local! {
    /// The app that was in front when the launcher opened.
    static BEFORE: RefCell<Option<Retained<NSRunningApplication>>> = const { RefCell::new(None) };
}

pub fn show(mtm: MainThreadMarker, window: &NSWindow) {
    if !window.canBecomeKeyWindow() {
        window.orderFrontRegardless();
        return;
    }
    if let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication()
        && !is_sneck(&front)
    {
        BEFORE.set(Some(front));
    }
    window.orderFrontRegardless();
    window.makeKeyWindow();
    if !is_panel(window) {
        // A plain window has the keyboard only in the active app.
        #[expect(deprecated, reason = "the newer one asks, and may be refused")]
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    }
    // Keys that reach the window go on to the page, also if nobody chose it yet.
    if let Some(page) = page_in(window)
        && window
            .firstResponder()
            .is_none_or(|focus| focus.isKindOfClass(NSWindow::class()))
    {
        window.makeFirstResponder(Some(&page));
    }
}

fn page_in(window: &NSWindow) -> Option<Retained<NSView>> {
    let class = AnyClass::get(c"WKWebView")?;
    let content = window.contentView()?;
    content
        .subviews()
        .iter()
        .find(|view| view.isKindOfClass(class))
}

pub fn hide(mtm: MainThreadMarker, window: &NSWindow) {
    window.orderOut(None);
    // Usually the app before never stopped being the active one, and has the
    // keyboard again by itself.
    let front = NSWorkspace::sharedWorkspace().frontmostApplication();
    let app = NSApplication::sharedApplication(mtm);
    // The settings are a usual window, and the approval is a panel like this one. The
    // icon in the menu bar has a window as well, which counts for nothing here.
    let another = |other: &NSWindow| {
        other.isVisible()
            && other.canBecomeKeyWindow()
            && (other.canBecomeMainWindow() || is_panel(other))
    };
    if !front.is_some_and(|front| is_sneck(&front))
        || app.windows().iter().any(|other| another(&other))
    {
        return;
    }
    let Some(before) = BEFORE.take() else {
        return;
    };
    let nothing_more = NSApplicationActivationOptions::empty();
    // Since macOS 14 an app has to let another one go first.
    if app.respondsToSelector(sel!(yieldActivationToApplication:)) {
        app.yieldActivationToApplication(&before);
        let sneck = NSRunningApplication::currentApplication();
        before.activateFromApplication_options(&sneck, nothing_more);
    } else {
        before.activateWithOptions(nothing_more);
    }
}

fn is_sneck(app: &NSRunningApplication) -> bool {
    app.processIdentifier().unsigned_abs() == std::process::id()
}
