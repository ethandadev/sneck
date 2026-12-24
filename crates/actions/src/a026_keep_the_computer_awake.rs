//! Action 26: Keep the computer awake.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("keep-the-computer-awake")
}
