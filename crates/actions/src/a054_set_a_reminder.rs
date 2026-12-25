//! Action 54: Set a reminder.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("set-a-reminder")
}
