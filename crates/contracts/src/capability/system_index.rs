use super::{FileKind, Later, unsupported_later};
use crate::task::Cancellation;
use crate::value::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexQuery {
    /// Matched against file names, as typed.
    pub text: String,
    /// Search only below these. Everywhere if empty.
    pub folders: Vec<String>,
    /// Look inside files too.
    pub contents: bool,
    pub most: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHit {
    pub path: String,
    pub kind: FileKind,
    pub changed_at: Option<Timestamp>,
    pub opened_at: Option<Timestamp>,
}

/// What the index found, in no particular order, because Sneck ranks it itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexHits {
    pub hits: Vec<FileHit>,
    /// There were more than `most`. Names that are or start with the text were
    /// kept first, and after them what was opened most recently.
    pub more: bool,
}

/// Spotlight or Windows Search.
pub trait SystemIndex: Send + Sync {
    fn search(&self, _query: IndexQuery, _cancel: Cancellation) -> Later<'_, IndexHits> {
        unsupported_later()
    }
}
