//! Action 94: Translate to or from Morse code.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("translate-to-or-from-morse-code")
}
