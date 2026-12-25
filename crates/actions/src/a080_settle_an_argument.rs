//! Action 80: Settle an argument.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("settle-an-argument")
}
