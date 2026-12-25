//! Action 6: Paste as plain text.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("paste-as-plain-text")
}
