//! Action 79: Test my typing speed.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("test-my-typing-speed")
}
