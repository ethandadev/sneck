//! Action 31: Restart, shut down, or log out.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("restart-shut-down-or-log-out")
}
