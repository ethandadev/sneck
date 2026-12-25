use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::message::{Message, Method, Party, Request};

pub const METHODS: &[Method] = &[Method::request::<RunLauncherCommand>()];

/// The person picked something in the launcher's own menu. The window has the
/// words for each entry. The menus of the tray icon and of the menu bar icon have
/// the same list, and the launcher draws those itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunLauncherCommand {
    pub command: LauncherCommand,
}

/// What Sneck does with itself. None of these is an action: they have no entry in
/// the catalog and no operation, and no action, extension or model can ask for
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LauncherCommand {
    /// Opens the settings window, or brings it to the front.
    OpenSettings,
    /// Asks on the internet whether there is a newer version, so the window marks
    /// this entry as leaving. It installs nothing.
    CheckForUpdate,
    /// Ends Sneck and everything that it runs. The reply comes before that.
    Quit,
}

/// It worked. If it did not, the reply is a problem, such as being offline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct LauncherCommandRan {
    /// What the person should read now, such as that this is the newest version.
    pub message: Option<String>,
}

impl Message for RunLauncherCommand {
    const METHOD: &'static str = "app.run";
    const SENDERS: &'static [Party] = &[Party::MainWindow, Party::SettingsWindow];
}

impl Request for RunLauncherCommand {
    type Reply = LauncherCommandRan;
}
