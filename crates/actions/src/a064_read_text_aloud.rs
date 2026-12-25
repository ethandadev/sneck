//! Action 64: Read text aloud.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("read-text-aloud")
}
