//! Action 20: Convert a color.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("convert-a-color")
}
