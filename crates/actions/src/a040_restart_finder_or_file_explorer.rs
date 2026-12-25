//! Action 40: Restart Finder or File Explorer.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("restart-finder-or-file-explorer")
}
