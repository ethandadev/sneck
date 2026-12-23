use super::{Answer, Later, unsupported, unsupported_later};
use crate::names::{FieldName, RecordId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// Showing one with the same id again replaces the first, so an alert never
    /// appears twice.
    pub id: RecordId,
    pub title: String,
    pub text: String,
    pub sound: bool,
    pub buttons: Vec<NotificationButton>,
    /// Stays until the person closes it, if the system allows that.
    pub stays: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationButton {
    pub id: FieldName,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationAnswer {
    pub id: RecordId,
    /// Nothing for a click on the notification itself.
    pub button: Option<FieldName>,
}

/// Sneck keeps the time itself and asks for a notification when it is due. The
/// system is not told in advance, because it would show it without Sneck.
pub trait Notifications: Send + Sync {
    fn show(&self, _notification: Notification) -> Later<'_, ()> {
        unsupported_later()
    }

    /// Calls back when the person uses a notification, from any thread, for as
    /// long as the launcher runs. An answer that started Sneck comes first.
    fn watch(&self, _on_answer: Box<dyn Fn(NotificationAnswer) + Send + Sync>) -> Answer<()> {
        unsupported()
    }

    /// Takes it away if it is still there.
    fn remove<'a>(&'a self, _id: &'a RecordId) -> Later<'a, ()> {
        unsupported_later()
    }
}
