//! Action 83: Translate to office speak.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("translate-to-office-speak")
}
