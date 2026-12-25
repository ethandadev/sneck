//! Action 43: Rename several files.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("rename-several-files")
}
