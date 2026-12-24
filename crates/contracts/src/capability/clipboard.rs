use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Answer, Later, MayAsk, unsupported, unsupported_later};

/// What is on the clipboard. Anything can be there at once.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct ClipboardContents {
    pub text: Option<String>,
    pub html: Option<String>,
    /// Full paths of copied files. Sneck puts only paths there that `is_local_path`
    /// accepts, and what another app copied can have others.
    pub files: Vec<String>,
    /// A PNG.
    pub image: Option<Vec<u8>>,
}

/// Says what kind of thing is there and never what it is, because this text can
/// end up in a log.
impl std::fmt::Debug for ClipboardContents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClipboardContents")
            .field("text_bytes", &self.text.as_ref().map(String::len))
            .field("html_bytes", &self.html.as_ref().map(String::len))
            .field("files", &self.files.len())
            .field("image_bytes", &self.image.as_ref().map(Vec::len))
            .finish()
    }
}

/// What the app that copied it asked for. Clipboard history skips an item with
/// any of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipboardMarks {
    /// A password or another secret.
    pub concealed: bool,
    pub transient: bool,
    /// An app copied it without being asked to.
    pub automatic: bool,
    /// Windows: kept out of clipboard history.
    pub excluded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    pub contents: ClipboardContents,
    pub marks: ClipboardMarks,
    /// Goes up with every change, also with Sneck's own.
    pub change: u64,
}

/// Who may keep what Sneck copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum CopyPrivacy {
    /// Stays off cloud clipboards. Used unless there is a reason not to.
    #[default]
    ThisComputer,
    /// Also marked so that clipboard histories skip it.
    Secret,
    /// May go to the person's other devices.
    Everywhere,
}

pub trait Clipboard: Send + Sync {
    /// The number of the last change. Cheap enough to ask a few times a second.
    fn change(&self) -> Answer<u64> {
        unsupported()
    }

    /// What another app copied can need a permission. Without it the answer is
    /// `PermissionMissing` and never an empty clipboard.
    fn read(&self, _may_ask: MayAsk) -> Later<'_, Copied> {
        unsupported_later()
    }

    /// Replaces everything on it and returns the number of this change, so that
    /// the clipboard history can skip Sneck's own copies.
    fn write(&self, _contents: ClipboardContents, _privacy: CopyPrivacy) -> Later<'_, u64> {
        unsupported_later()
    }
}
