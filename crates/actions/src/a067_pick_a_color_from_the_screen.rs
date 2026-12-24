//! Action 67: Pick a color from the screen.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("pick-a-color-from-the-screen")
}
