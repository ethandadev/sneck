//! Action 17: Convert a timestamp.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("convert-a-timestamp")
}
