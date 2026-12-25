//! Action 21: Check color contrast.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("check-color-contrast")
}
