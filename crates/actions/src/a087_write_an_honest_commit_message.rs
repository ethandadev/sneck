//! Action 87: Write an honest commit message.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("write-an-honest-commit-message")
}
