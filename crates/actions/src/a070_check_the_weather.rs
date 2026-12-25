//! Action 70: Check the weather.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("check-the-weather")
}
