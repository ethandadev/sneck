//! Action 33: Empty the Trash or Recycle Bin.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("empty-the-trash-or-recycle-bin")
}
