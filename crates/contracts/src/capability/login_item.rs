use super::{Later, unsupported_later};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginItemState {
    Off,
    On,
    /// Sneck asked for it, and the person still has to allow it in the settings
    /// of the system.
    NeedsApproval,
}

/// Starting Sneck when the person logs in. The system has its own switch for
/// this, so ask each time and keep no copy of the answer.
pub trait LoginItem: Send + Sync {
    fn state(&self) -> Later<'_, LoginItemState> {
        unsupported_later()
    }

    /// Returns the state it has afterwards.
    fn set(&self, _on: bool) -> Later<'_, LoginItemState> {
        unsupported_later()
    }
}
