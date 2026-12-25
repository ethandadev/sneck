//! Action 58: Capture a note.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("capture-a-note")
}
