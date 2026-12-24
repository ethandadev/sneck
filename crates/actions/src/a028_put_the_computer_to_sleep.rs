//! Action 28: Put the computer to sleep.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("put-the-computer-to-sleep")
}
