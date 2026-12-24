//! Action 68: Copy text from the screen.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("copy-text-from-the-screen")
}
