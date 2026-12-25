//! Action 51: Start a timer.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("start-a-timer")
}
