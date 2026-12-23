//! A notification that macOS shows at a set time, also if the Mac slept then.

use std::sync::{Once, mpsc};
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNTimeIntervalNotificationTrigger,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};

const ID: &str = "sneck.launcher.visit.reminder";
const PATIENCE: Duration = Duration::from_secs(5);
/// Long enough to read the question of macOS and answer it.
const ANSWER: Duration = Duration::from_secs(120);

define_class!(
    // SAFETY: NSObject has no rules for subclasses.
    #[unsafe(super(NSObject))]
    #[name = "SneckVisitReminders"]
    struct Shower;

    // SAFETY: nothing to add to what NSObject does.
    unsafe impl NSObjectProtocol for Shower {}

    // SAFETY: the method has the documented form.
    unsafe impl UNUserNotificationCenterDelegate for Shower {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            answer: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            answer
                .call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List,));
        }
    }
);

/// Without this, macOS shows nothing while our own window is in front. Call it
/// when the app starts, because a notification may be waiting.
pub fn show_always() {
    static ONCE: Once = Once::new();
    // macOS ends a program that asks for notifications and is not in an app.
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    ONCE.call_once(|| {
        // SAFETY: NSObject's init takes nothing.
        let shower: Retained<Shower> = unsafe { msg_send![Shower::alloc(), init] };
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*shower)));
        // The center does not keep it, and it is needed until the app ends.
        std::mem::forget(shower);
    });
}

/// macOS asks the owner once. Do not call it on the main thread.
pub fn ask() -> bool {
    let (sender, receiver) = mpsc::channel();
    let answered = RcBlock::new(move |allowed: Bool, _: *mut NSError| {
        // The receiver may have stopped waiting.
        let _ = sender.send(allowed.as_bool());
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert,
            &answered,
        );
    receiver.recv_timeout(ANSWER).unwrap_or(false)
}

pub fn schedule(title: &str, text: &str, after: Duration) -> bool {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(text));
    let when = UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(
        after.as_secs_f64(),
        false,
    );
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(ID),
        &content,
        Some(&when),
    );
    let (sender, receiver) = mpsc::channel();
    let added = RcBlock::new(move |error: *mut NSError| {
        // The receiver may have stopped waiting.
        let _ = sender.send(error.is_null());
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, Some(&added));
    receiver.recv_timeout(PATIENCE).unwrap_or(false)
}

/// How many of our notifications macOS has shown and still lists.
pub fn shown() -> Option<u32> {
    let (sender, receiver) = mpsc::channel();
    let listed = RcBlock::new(move |shown: std::ptr::NonNull<NSArray<UNNotification>>| {
        // SAFETY: macOS hands over a valid array for the time of this call.
        let shown = unsafe { shown.as_ref() };
        let ours = shown
            .iter()
            .filter(|one| one.request().identifier().to_string() == ID)
            .count();
        // The receiver may have stopped waiting.
        let _ = sender.send(u32::try_from(ours).unwrap_or(u32::MAX));
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getDeliveredNotificationsWithCompletionHandler(&listed);
    receiver.recv_timeout(PATIENCE).ok()
}

pub fn remove() {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let ours = NSArray::from_retained_slice(&[NSString::from_str(ID)]);
    center.removePendingNotificationRequestsWithIdentifiers(&ours);
    center.removeDeliveredNotificationsWithIdentifiers(&ours);
}
