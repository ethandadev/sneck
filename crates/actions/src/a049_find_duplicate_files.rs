//! Action 49: Find duplicate files.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("find-duplicate-files")
}
