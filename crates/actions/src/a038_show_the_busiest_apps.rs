//! Action 38: Show the busiest apps.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("show-the-busiest-apps")
}
