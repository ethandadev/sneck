//! A notification that Windows shows at a set time, also if the PC slept then.
//!
//! It needs the Start menu shortcut that the install script makes, because
//! Windows takes the name of the app from there.

use std::time::Duration;

use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::DateTime;
use windows::UI::Notifications::{
    NotificationSetting, ScheduledToastNotification, ToastNotificationManager, ToastNotifier,
};
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::core::{HSTRING, Result, h};

const APP: &HSTRING = h!("sneck.launcher");
const GROUP: &HSTRING = h!("visit");
const TAG: &HSTRING = h!("reminder");

fn notifier() -> Result<ToastNotifier> {
    ToastNotificationManager::CreateToastNotifierWithId(APP)
}

/// Windows shows notifications of installed programs without asking. This says
/// whether they are switched on.
pub fn ask() -> bool {
    notifier().and_then(|notifier| notifier.Setting()) == Ok(NotificationSetting::Enabled)
}

pub fn schedule(title: &str, text: &str, after: Duration) -> bool {
    let schedule = || -> Result<()> {
        let content = XmlDocument::new()?;
        // Both texts are ours and hold no characters with a meaning in XML.
        content.LoadXml(&HSTRING::from(format!(
            "<toast><visual><binding template=\"ToastGeneric\">\
             <text>{title}</text><text>{text}</text></binding></visual></toast>"
        )))?;
        // SAFETY: it takes nothing.
        let now = unsafe { GetSystemTimePreciseAsFileTime() };
        let now = (i64::from(now.dwHighDateTime) << 32) | i64::from(now.dwLowDateTime);
        let when = DateTime {
            // Both count steps of 100 ns since 1601.
            UniversalTime: now + (after.as_nanos() / 100) as i64,
        };
        let toast = ScheduledToastNotification::CreateScheduledToastNotification(&content, when)?;
        toast.SetTag(TAG)?;
        toast.SetGroup(GROUP)?;
        notifier()?.AddToSchedule(&toast)
    };
    schedule().is_ok()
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
