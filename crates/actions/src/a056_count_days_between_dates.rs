//! Action 56: Count days between dates.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("count-days-between-dates")
}
