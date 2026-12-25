//! Action 81: Invent a meeting excuse.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("invent-a-meeting-excuse")
}
