//! Action 50: Open a terminal here.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("open-a-terminal-here")
}
