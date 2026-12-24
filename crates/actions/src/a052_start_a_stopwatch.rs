//! Action 52: Start a stopwatch.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("start-a-stopwatch")
}
