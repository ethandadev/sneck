//! Action 29: Turn dark mode on or off.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("turn-dark-mode-on-or-off")
}
