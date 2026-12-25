//! Action 60: Show a month calendar.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("show-a-month-calendar")
}
