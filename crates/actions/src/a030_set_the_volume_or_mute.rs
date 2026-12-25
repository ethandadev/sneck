//! Action 30: Set the volume or mute.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("set-the-volume-or-mute")
}
