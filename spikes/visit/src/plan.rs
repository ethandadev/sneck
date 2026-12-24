//! Which tests there are, in which order, and what is left to do.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Test {
    Permissions,
    Browser,
    FullScreen,
    Terminal,
    Electron,
    Overlay,
    Programs,
    Reminder,
    Update,
    Lock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum System {
    Macos,
    Windows,
    /// Any other system. Only the test of the bundled programs runs there, which
    /// is enough to try the screens while building them.
    Other,
}

impl System {
    pub const HERE: Self = if cfg!(target_os = "macos") {
        Self::Macos
    } else if cfg!(windows) {
        Self::Windows
    } else {
        Self::Other
    };

    /// The tests in the order the visit goes through them. Those that need no
    /// help from the owner come early, and locking the screen comes last.
    pub fn tests(self) -> &'static [Test] {
        use Test::{
            Browser, Electron, FullScreen, Lock, Overlay, Permissions, Programs, Reminder,
            Terminal, Update,
        };
        match self {
            Self::Macos => &[
                Permissions,
                Programs,
                Browser,
                FullScreen,
                Terminal,
                Electron,
                Overlay,
                Reminder,
                Update,
                Lock,
            ],
            Self::Windows => &[
                Programs, Browser, FullScreen, Terminal, Electron, Overlay, Reminder, Update,
            ],
            Self::Other => &[Programs],
        }
    }
}

impl Test {
    pub fn name(self) -> &'static str {
        match self {
            Self::Permissions => "Permissions",
            Self::Browser => "Paste, browser",
            Self::FullScreen => "Paste, full screen",
            Self::Terminal => "Paste, terminal",
            Self::Electron => "Paste, Electron app",
            Self::Overlay => "Click through",
            Self::Programs => "Bundled programs",
            Self::Reminder => "Notification, short sleep",
            Self::Update => "Update",
            Self::Lock => "Lock the screen",
        }
    }
}
