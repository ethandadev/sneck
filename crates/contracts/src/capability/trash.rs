use super::{FileInfo, Later, unsupported_later};
use crate::action::{Target, TargetKind};

/// What is in the Trash or in the Recycle Bin, on every drive together.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrashSummary {
    pub items: u64,
    /// The same text means the same items. It is a hash over every item, with
    /// the path it came from, its size and the time it was put there.
    pub contents: String,
    /// Nothing if the size of any item is not known.
    pub bytes: Option<u64>,
    /// The first ten names.
    pub names: Vec<String>,
    /// The drives with items, and `iCloud Drive` if it has some.
    pub places: Vec<String>,
}

impl TrashSummary {
    pub fn target(&self, name: &str) -> Target {
        let mut target = Target::new(TargetKind::Trash, "trash", name)
            .fact("items", self.items)
            .fact("contents", self.contents.as_str())
            .fact("places", self.places.clone());
        if let Some(bytes) = self.bytes {
            target = target.fact("bytes", bytes);
        }
        self.names
            .iter()
            .fold(target, |target, name| target.show(name))
    }
}

pub trait Trash: Send + Sync {
    fn summary(&self) -> Later<'_, TrashSummary> {
        unsupported_later()
    }

    /// Deletes everything in it for good. Never call this when it is empty. A
    /// time limit is a failure that may have happened, so count again.
    fn empty(&self) -> Later<'_, ()> {
        unsupported_later()
    }

    /// Moves one file there, if it is still the one that was shown. Answers with
    /// the file at its new place, for Undo, or with nothing if the system does
    /// not say where that is. `Blocked` rather than deleted for good, which some
    /// drives would do.
    fn put<'a>(&'a self, _file: &'a FileInfo) -> Later<'a, Option<FileInfo>> {
        unsupported_later()
    }

    /// Moves a file from the trash to a full path, which the call has as a target
    /// next to the file. `Blocked` if that name is taken or this is another file
    /// by now.
    fn put_back<'a>(&'a self, _file: &'a FileInfo, _to: &'a str) -> Later<'a, FileInfo> {
        unsupported_later()
    }
}
