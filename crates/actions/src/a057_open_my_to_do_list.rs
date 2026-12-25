//! Action 57: Open my to-do list.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("open-my-to-do-list")
}
