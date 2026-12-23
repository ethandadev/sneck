//! The launcher window and the click-through overlay on macOS.
//!
//! macOS gives a window the keyboard without bringing its app to the front only
//! if it is an `NSPanel` that was made with the nonactivating style. Changing the
//! style later does not reach the window server. Tauri makes an `NSWindow`, so
//! its content moves into a panel of our own, and the Tauri window stays hidden.

use std::cell::RefCell;
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSScreen, NSStatusWindowLevel, NSView,
    NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSNumber, NSObjectNSKeyValueCoding, NSPoint, NSRect, NSSize, ns_string};
use tauri::WebviewWindow;

define_class!(
    // SAFETY: NSPanel has no rules for subclasses that this breaks.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "SneckVisitPanel"]
    struct Panel;

    impl Panel {
        // A panel without a title bar would refuse the keyboard.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            !self.ignoresMouseEvents()
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }
    }
);

struct Placed {
    panel: Retained<Panel>,
    page: Retained<NSView>,
}

thread_local! {
    /// The panels by the label of the Tauri window. Only the main thread has any.
    static PANELS: RefCell<HashMap<String, Placed>> = RefCell::default();
}

fn with<T>(label: &str, work: impl FnOnce(&Placed) -> T) -> Option<T> {
    PANELS.with_borrow(|panels| panels.get(label).map(work))
}

fn make(window: &WebviewWindow, overlay: bool) -> tauri::Result<()> {
    let label = window.label().to_owned();
    window.with_webview(move |webview| {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        // SAFETY: Tauri hands out its web view, which is an NSView and lives as
        // long as the window. We keep our own reference.
        let page = unsafe { Retained::retain(webview.inner().cast::<NSView>()) };
        let Some(page) = page else {
            return;
        };
        let Some(content) = page.window().and_then(|window| window.contentView()) else {
            return;
        };
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: the designated initializer of NSPanel, with its own types.
        let panel: Retained<Panel> = unsafe {
            msg_send![
                Panel::alloc(main),
                initWithContentRect: content.frame(),
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        // SAFETY: we keep the panel, so closing it must not free it.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(NSStatusWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setHidesOnDeactivate(false);
        panel.setHasShadow(!overlay);
        if overlay {
            panel.setIgnoresMouseEvents(true);
            panel.setOpaque(false);
            panel.setBackgroundColor(Some(&NSColor::clearColor()));
            // The web view has no public switch for this.
            // SAFETY: the key exists and takes a number.
            unsafe {
                page.setValue_forKey(
                    Some(&NSNumber::new_bool(false)),
                    ns_string!("drawsBackground"),
                );
            }
        }
        panel.setContentView(Some(&content));
        PANELS.with_borrow_mut(|panels| panels.insert(label, Placed { panel, page }));
    })
}

pub fn make_launcher(window: &WebviewWindow) -> tauri::Result<()> {
    make(window, false)
}

pub fn make_overlay(window: &WebviewWindow) -> tauri::Result<()> {
    make(window, true)
}

/// Shows the launcher in the upper part of the screen with the keyboard, without
/// bringing the app to the front.
pub fn show(label: &str) {
    let main = MainThreadMarker::new().and_then(NSScreen::mainScreen);
    with(label, |placed| {
        if let Some(screen) = main {
            let area = screen.visibleFrame();
            let size = placed.panel.frame().size;
            placed.panel.setFrameOrigin(NSPoint {
                x: area.origin.x + (area.size.width - size.width) / 2.0,
                y: area.origin.y + (area.size.height - size.height) * 0.7,
            });
        }
        placed.panel.makeKeyAndOrderFront(None);
        placed.panel.makeFirstResponder(Some(&placed.page));
    });
}

/// Hides the launcher. The keyboard goes back by itself, because the other app
/// never stopped being the active one.
pub fn hide(label: &str, _: Option<super::front::Front>) {
    with(label, |placed| placed.panel.orderOut(None));
}

pub fn has_keyboard(label: &str) -> bool {
    with(label, |placed| placed.panel.isKeyWindow()).unwrap_or(false)
}

/// Covers a screen. The numbers are points from the top left of the main screen.
pub fn cover(label: &str, (x, y): (f64, f64), (width, height): (f64, f64)) {
    let first = MainThreadMarker::new().and_then(|main| NSScreen::screens(main).firstObject());
    let Some(first) = first else {
        return;
    };
    with(label, |placed| {
        let origin = NSPoint {
            x,
            y: first.frame().size.height - y - height,
        };
        let frame = NSRect::new(origin, NSSize { width, height });
        placed.panel.setFrame_display(frame, true);
        placed.panel.orderFrontRegardless();
    });
}

/// Takes the panel away for good. The Tauri window can be closed afterwards.
pub fn remove(label: &str) {
    PANELS.with_borrow_mut(|panels| {
        if let Some(placed) = panels.remove(label) {
            placed.panel.orderOut(None);
        }
    });
}
