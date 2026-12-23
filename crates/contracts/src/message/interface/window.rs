use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::capability::{AppInfo, Look};
use crate::message::{Message, Method, Party, Request};
use crate::system::{Permission, System};
use crate::view::Kept;

pub const METHODS: &[Method] = &[
    Method::notice::<WindowShown>(),
    Method::request::<ClearWindow>(),
    Method::notice::<HideWindow>(),
    Method::notice::<LookChanged>(),
    Method::notice::<AskPermission>(),
];

/// The window is on the screen and has the keyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct WindowShown {
    pub system: System,
    /// Goes to the permission names in `system`.
    pub system_version: (u32, u32),
    pub look: Look,
    /// Something to say first, such as a hotkey that another app holds.
    pub message: Option<String>,
    /// The text of the main search, if it should be there again.
    pub search: Option<String>,
}

/// Asks the window to forget everything it shows and raise its `Generation`, so
/// that no late answer brings it back. The launcher hides it after the reply, or
/// after a short time without one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClearWindow {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Cleared {
    /// What was in the view that was open. The launcher gives it back with
    /// `view.opened` if the person should find that view again.
    pub kept: Option<Kept>,
}

/// The person pressed Esc in the main search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HideWindow {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LookChanged {
    pub look: Look,
}

/// The person wants to give a permission now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct AskPermission {
    pub permission: Permission,
    /// The one from the problem `PermissionMissing`.
    pub app: Option<AppInfo>,
}

impl Message for WindowShown {
    const METHOD: &'static str = "window.shown";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ClearWindow {
    const METHOD: &'static str = "window.clear";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Request for ClearWindow {
    type Reply = Cleared;
}

impl Message for HideWindow {
    const METHOD: &'static str = "window.hide";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Message for LookChanged {
    const METHOD: &'static str = "window.look-changed";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for AskPermission {
    const METHOD: &'static str = "window.ask-permission";
    const SENDERS: &'static [Party] = &[Party::MainWindow, Party::SettingsWindow];
}
