//! Action 37: Show computer details.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("show-computer-details")
}
