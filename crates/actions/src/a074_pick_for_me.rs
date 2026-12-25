//! Action 74: Pick for me.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("pick-for-me")
}
