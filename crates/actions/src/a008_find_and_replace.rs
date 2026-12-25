//! Action 8: Find and replace.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("find-and-replace")
}
