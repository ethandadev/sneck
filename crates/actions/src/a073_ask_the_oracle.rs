//! Action 73: Ask the oracle.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("ask-the-oracle")
}
