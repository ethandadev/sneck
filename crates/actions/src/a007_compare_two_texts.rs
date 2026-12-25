//! Action 7: Compare two texts.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("compare-two-texts")
}
