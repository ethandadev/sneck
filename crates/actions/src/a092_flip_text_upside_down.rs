//! Action 92: Flip text upside down.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("flip-text-upside-down")
}
