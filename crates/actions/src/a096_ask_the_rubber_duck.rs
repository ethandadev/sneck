//! Action 96: Ask the rubber duck.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("ask-the-rubber-duck")
}
