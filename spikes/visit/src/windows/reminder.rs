//! A notification that Windows shows at a set time, also if the PC slept then.
//!
//! It needs the Start menu shortcut that the install script makes, because
//! Windows takes the name of the app from there.

use std::thread::sleep;
use std::time::Duration;

use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::DateTime;
use windows::UI::Notifications::{
    NotificationSetting, ScheduledToastNotification, ToastNotification, ToastNotificationManager,
    ToastNotifier,
};
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::core::{HSTRING, Result, h};

use crate::outcome::Value;
use crate::sleep::Allowed;

const APP: &HSTRING = h!("sneck.launcher");
const GROUP: &HSTRING = h!("visit");
const TAG: &HSTRING = h!("reminder");
const FIRST: &HSTRING = h!("first");
/// Long enough for Windows to take note of the first notification.
const A_MOMENT: Duration = Duration::from_secs(3);

fn notifier() -> Result<ToastNotifier> {
    ToastNotificationManager::CreateToastNotifierWithId(APP)
}

/// Whether notifications are switched on for Sneck. Windows does not ask the owner.
/// It may answer with the error 0x80070490, not found, as long as a program that is
/// no package has never shown one.
pub fn setting() -> Allowed {
    match notifier().and_then(|notifier| notifier.Setting()) {
        Ok(NotificationSetting::Enabled) => Allowed::Yes,
        Ok(_) => Allowed::No,
        Err(error) => Allowed::Unknown(Value::Error(error.code().0)),
    }
}

fn content(title: &str, text: &str, more: &str) -> Result<XmlDocument> {
    let content = XmlDocument::new()?;
    // All texts are ours and hold no characters with a meaning in XML.
    content.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\">\
         <text>{title}</text><text>{text}</text></binding></visual>{more}</toast>"
    )))?;
    Ok(content)
}

/// Shows a notification without a sound and takes it away again. Windows gets to
/// know the program that way. Before, it may drop a scheduled notification without
/// a word.
pub fn show_first() -> std::result::Result<(), Value> {
    let show = || -> Result<()> {
        let content = content(
            "Sneck gets ready",
            "The notification of the test comes later.",
            "<audio silent=\"true\"/>",
        )?;
        let toast = ToastNotification::CreateToastNotification(&content)?;
        toast.SetTag(FIRST)?;
        toast.SetGroup(GROUP)?;
        notifier()?.Show(&toast)?;
        sleep(A_MOMENT);
        // It may be gone already, and then this is an error.
        let _ = ToastNotificationManager::History()
            .and_then(|history| history.RemoveGroupedTagWithId(FIRST, GROUP, APP));
        Ok(())
    };
    show().map_err(|error| Value::Error(error.code().0))
}

/// An error says why Windows did not accept it.
pub fn schedule(title: &str, text: &str, after: Duration) -> std::result::Result<(), Value> {
    let schedule = || -> Result<bool> {
        // SAFETY: it takes nothing.
        let now = unsafe { GetSystemTimePreciseAsFileTime() };
        let now = (i64::from(now.dwHighDateTime) << 32) | i64::from(now.dwLowDateTime);
        let when = DateTime {
            // Both count steps of 100 ns since 1601.
            UniversalTime: now + (after.as_nanos() / 100) as i64,
        };
        let content = content(title, text, "")?;
        let toast = ScheduledToastNotification::CreateScheduledToastNotification(&content, when)?;
        toast.SetTag(TAG)?;
        toast.SetGroup(GROUP)?;
        let notifier = notifier()?;
        notifier.AddToSchedule(&toast)?;
        Ok(notifier
            .GetScheduledToastNotifications()?
            .into_iter()
            .any(|toast| toast.Tag().is_ok_and(|tag| &tag == TAG)))
    };
    match schedule() {
        Ok(true) => Ok(()),
        Ok(false) => Err(Value::Word("not in the list")),
        Err(error) => Err(Value::Error(error.code().0)),
    }
}

/// How many of our notifications Windows has shown and still lists.
pub fn shown() -> Option<u32> {
    let listed = ToastNotificationManager::History()
        .ok()?
        .GetHistoryWithId(APP)
        .ok()?;
    let ours = listed
        .into_iter()
        .filter(|toast| toast.Tag().is_ok_and(|tag| &tag == TAG))
        .count();
    u32::try_from(ours).ok()
}

pub fn remove() {
    let remove = || -> Result<()> {
        let notifier = notifier()?;
        for toast in notifier.GetScheduledToastNotifications()? {
            if toast.Tag()? == *TAG {
                notifier.RemoveFromSchedule(&toast)?;
            }
        }
        ToastNotificationManager::History()?.RemoveGroupedTagWithId(TAG, GROUP, APP)
    };
    // If there is nothing to remove, Windows says so with an error.
    let _ = remove();
}

/// Windows shows them while our window is in front too.
pub fn show_always() {}
