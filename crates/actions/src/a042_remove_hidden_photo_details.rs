//! Action 42: Remove hidden photo details.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("remove-hidden-photo-details")
}
