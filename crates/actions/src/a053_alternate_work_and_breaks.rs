//! Action 53: Alternate work and breaks.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("alternate-work-and-breaks")
}
