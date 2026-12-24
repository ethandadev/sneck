//! Action 22: Convert number bases.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("convert-number-bases")
}
