//! Chance, in two kinds that must not be mixed up.

use std::num::NonZeroU32;

/// The system could not give random bytes. Nothing may be made without them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("The system gave no secure random numbers")]
pub struct RandomError;

/// The system's secure source: keys, ids, passwords and UUIDs.
pub trait SecureRandom: Send + Sync {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError>;
}

/// Outcomes for games. A test gives the outcomes it wants, one after another.
pub trait Chance: Send + Sync {
    /// A number from 0 up to but not including `count`, all equally likely.
    fn pick(&self, count: NonZeroU32) -> u32;

    /// Heads is 0 and tails is 1.
    fn is_heads(&self) -> bool {
        const SIDES: NonZeroU32 = NonZeroU32::new(2).unwrap();
        self.pick(SIDES) == 0
    }
}
