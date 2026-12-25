//! Action 5: Remove duplicate lines.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("remove-duplicate-lines")
}
