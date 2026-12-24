//! Action 23: Look up an HTTP status code.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("look-up-an-http-status-code")
}
