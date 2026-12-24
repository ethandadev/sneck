//! A notification that macOS shows at a set time, also if the Mac slept then.

use std::sync::{Once, mpsc};
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNErrorCode, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNTimeIntervalNotificationTrigger,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};

use crate::outcome::Value;
use crate::sleep::Allowed;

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
pub fn ask() -> Allowed {
    let (sender, receiver) = mpsc::channel();
    let answered = RcBlock::new(move |allowed: Bool, error: *mut NSError| {
        // The receiver may have stopped waiting.
        let _ = sender.send((allowed.as_bool(), code(error)));
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert,
            &answered,
        );
    match receiver.recv_timeout(ANSWER) {
        Ok((true, _)) => Allowed::Yes,
        Ok((false, None)) => Allowed::No,
        Ok((false, Some(code))) if code == UNErrorCode::NotificationsNotAllowed.0 as i64 => {
            Allowed::No
        }
        Ok((false, Some(code))) => Allowed::Unknown(Value::Count(code)),
        Err(_) => Allowed::Unknown(Value::Word("no answer")),
    }
}

/// The number of an error, if there is one.
fn code(error: *mut NSError) -> Option<i64> {
    // SAFETY: macOS hands over an error or nothing, valid for the time of this call.
    unsafe { error.as_ref() }.map(|error| error.code() as i64)
}

/// An error says why macOS did not accept it.
pub fn schedule(title: &str, text: &str, after: Duration) -> Result<(), Value> {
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
        let _ = sender.send(code(error));
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, Some(&added));
    match receiver.recv_timeout(PATIENCE) {
        Ok(None) => Ok(()),
        Ok(Some(code)) => Err(Value::Count(code)),
        Err(_) => Err(Value::Word("no answer")),
    }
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
