//! Action 16: Hash text or a file.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("hash-text-or-a-file")
}
