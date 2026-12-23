//! The two systems and what differs between them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum System {
    Macos,
    Windows,
}

impl System {
    pub const ALL: [Self; 2] = [Self::Macos, Self::Windows];
}

/// Something that is the same on both systems, or has one form for each.
///
/// In `catalog.toml` that is `title = "Lock the screen"` or
/// `title = { macos = "Empty the Trash", windows = "Empty the Recycle Bin" }`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum PerSystem<T> {
    Same(T),
    Each { macos: T, windows: T },
}

impl<T> PerSystem<T> {
    pub fn on(&self, system: System) -> &T {
        match (self, system) {
            (Self::Same(value), _) => value,
            (Self::Each { macos, .. }, System::Macos) => macos,
            (Self::Each { windows, .. }, System::Windows) => windows,
        }
    }
}

/// A permission the person gives in the system's own settings. All of them are
/// macOS permissions. Windows asks for none of what Sneck does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    /// Read the selection, paste and move windows.
    Accessibility,
    /// Ask Finder for the front folder, the selected files and the Trash.
    AutomationFinder,
    /// Ask to restart, shut down or log out.
    AutomationLoginWindow,
    /// Switch dark mode.
    AutomationSystemEvents,
    /// Read what another app copied.
    Clipboard,
    /// Open files in Desktop, Documents and Downloads.
    FilesAndFolders,
    /// Read a color, a QR code or text from the screen.
    ScreenRecording,
    Notifications,
}

impl Permission {
    /// A slice, so that one more breaks nobody.
    pub const ALL: &[Self] = &[
        Self::Accessibility,
        Self::AutomationFinder,
        Self::AutomationLoginWindow,
        Self::AutomationSystemEvents,
        Self::Clipboard,
        Self::FilesAndFolders,
        Self::ScreenRecording,
        Self::Notifications,
    ];

    /// The name in System Settings, which depends on the macOS version.
    pub fn name(self, macos: (u32, u32)) -> &'static str {
        match self {
            Self::Accessibility if macos < (27, 0) => "Accessibility",
            Self::Accessibility if macos < (27, 3) => "Device Control and Data Access",
            Self::Accessibility => "System & App Protection Override",
            Self::AutomationFinder => "Automation (Finder)",
            Self::AutomationLoginWindow => "Automation (loginwindow)",
            Self::AutomationSystemEvents => "Automation (System Events)",
            Self::Clipboard => "Paste from Other Apps",
            Self::FilesAndFolders => "Files & Folders",
            Self::ScreenRecording => "Screen & System Audio Recording",
            Self::Notifications => "Notifications",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_has_three_names() {
        let name = |version| Permission::Accessibility.name(version);
        assert_eq!(name((26, 5)), "Accessibility");
        assert_eq!(name((27, 0)), "Device Control and Data Access");
        assert_eq!(name((27, 2)), "Device Control and Data Access");
        assert_eq!(name((27, 3)), "System & App Protection Override");
        assert_eq!(name((28, 0)), "System & App Protection Override");
    }
}
