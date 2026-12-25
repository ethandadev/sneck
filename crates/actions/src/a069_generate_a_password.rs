//! Action 69: Generate a password.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("generate-a-password")
}
