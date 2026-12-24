//! Action 36: Quit all other apps.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("quit-all-other-apps")
}
