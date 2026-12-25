//! Action 77: Guess the number.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("guess-the-number")
}
