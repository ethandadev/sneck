//! Action 91: Make text sarcastic.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("make-text-sarcastic")
}
