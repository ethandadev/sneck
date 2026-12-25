//! Action 90: Resign from something small.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("resign-from-something-small")
}
