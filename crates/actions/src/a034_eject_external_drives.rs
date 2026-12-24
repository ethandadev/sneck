//! Action 34: Eject external drives.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("eject-external-drives")
}
