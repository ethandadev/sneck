//! Action 84: Price this meeting.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("price-this-meeting")
}
