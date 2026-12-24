//! Action 82: Give myself a promotion.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("give-myself-a-promotion")
}
