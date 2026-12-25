//! Action 10: Clean a link.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("clean-a-link")
}
