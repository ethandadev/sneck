//! A window that takes the keyboard while another app stays in front, as the
//! launcher has to.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{ClassType, MainThreadMarker, define_class};
use objc2_app_kit::{
    NSPanel, NSResponder, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSObject, NSObjectProtocol};
use serde_json::{Value, json};

define_class!(
    // SAFETY: NSPanel allows subclasses, and this one adds no memory.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = objc2::MainThreadOnly]
    #[name = "SneckGlassPanel"]
    struct Panel;

    unsafe impl NSObjectProtocol for Panel {}

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

/// Changes the class of the window that tao made, because tao cannot make a
/// panel itself. It has to happen before the glass is added.
pub fn convert(_: MainThreadMarker, window: &NSWindow) -> Value {
    let (before, panel) = (window.class(), Panel::class());
    // SAFETY: The window is an object of its own on the heap.
    let room = unsafe { libc::malloc_size(std::ptr::from_ref(window).cast::<c_void>()) };
    let sizes = json!({
        "window class": before.name().to_string_lossy(),
        "window bytes": before.instance_size(),
        "panel bytes": panel.instance_size(),
        "bytes that the system gave the window": room,
    });
    if room < panel.instance_size() {
        return json!({ "converted": false, "sizes": sizes });
    }
    let object: &AnyObject = window;
    // SAFETY: Both classes come from NSWindow, and the memory is large enough.
    unsafe { AnyObject::set_class(object, panel) };
    window.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.setHidesOnDeactivate(false);
    json!({ "converted": true, "sizes": sizes })
}

/// The name of a class, which tells whether the conversion is still in place.
pub fn class_of(window: &Retained<NSWindow>) -> String {
    let class: &AnyClass = window.class();
    class.name().to_string_lossy().into_owned()
}
