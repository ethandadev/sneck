//! Action 27: Lock the screen.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("lock-the-screen")
}
