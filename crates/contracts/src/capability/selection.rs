use std::ops::RangeInclusive;

use super::{Front, Later, MayAsk, unsupported_later};

#[derive(Clone, PartialEq, Eq)]
pub enum Selected {
    Text(String),
    /// The app says that nothing is selected.
    Nothing,
    /// The app does not tell, so `text_by_copying` may know more.
    AppDoesNotSay,
}

/// What came out of a copy command.
#[derive(Clone, PartialEq, Eq)]
pub struct CopiedSelection {
    pub text: Option<String>,
    /// The numbers of the clipboard changes that this caused, for the clipboard
    /// history to skip.
    pub changes: RangeInclusive<u64>,
}

/// Both leave the text out, because this can end up in a log.
impl std::fmt::Debug for Selected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Nothing => f.write_str("Nothing"),
            Self::AppDoesNotSay => f.write_str("AppDoesNotSay"),
        }
    }
}

impl std::fmt::Debug for CopiedSelection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CopiedSelection")
            .field("text_bytes", &self.text.as_ref().map(String::len))
            .field("changes", &self.changes)
            .finish()
    }
}

pub trait Selection: Send + Sync {
    /// Changes nothing.
    fn text<'a>(&'a self, _from: &'a Front, _may_ask: MayAsk) -> Later<'a, Selected> {
        unsupported_later()
    }

    /// Sends one copy command, reads the clipboard and puts back what was there.
    /// Refuses a terminal on Windows, where Ctrl+C can stop a program.
    fn text_by_copying<'a>(
        &'a self,
        _from: &'a Front,
        _may_ask: MayAsk,
    ) -> Later<'a, CopiedSelection> {
        unsupported_later()
    }
}
