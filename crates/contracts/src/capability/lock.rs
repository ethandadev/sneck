use super::{Later, unsupported_later};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    Locked,
    Unlocked,
    /// The system does not say. Never report this as locked.
    Unknown,
}

pub trait Lock: Send + Sync {
    /// Starts locking. An answer means only that it started.
    fn lock(&self) -> Later<'_, ()> {
        unsupported_later()
    }

    fn state(&self) -> Later<'_, LockState> {
        unsupported_later()
    }
}
