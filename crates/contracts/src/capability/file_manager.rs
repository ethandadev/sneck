use super::{Front, Later, MayAsk, unsupported_later};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontFolder {
    /// Its full path.
    Folder(String),
    /// No window is open, so the desktop can stand in.
    NoWindow,
    /// The window shows something that is no folder on this computer, such as
    /// search results or the inside of a zip file. Refuse, and say its name.
    NotAFolder { name: String },
}

/// Finder or File Explorer.
pub trait FileManager: Send + Sync {
    fn front_folder<'a>(&'a self, _front: &'a Front, _may_ask: MayAsk) -> Later<'a, FrontFolder> {
        unsupported_later()
    }

    /// Full paths of the selected files, in the order shown.
    fn selected_files<'a>(&'a self, _front: &'a Front, _may_ask: MayAsk) -> Later<'a, Vec<String>> {
        unsupported_later()
    }

    /// Shows a file in its folder. The call has it as a target, as for
    /// `OpenTarget::Path`.
    fn reveal<'a>(&'a self, _path: &'a str) -> Later<'a, ()> {
        unsupported_later()
    }

    /// Closes it and opens it again. Copies in progress may stop.
    fn restart(&self) -> Later<'_, ()> {
        unsupported_later()
    }
}
