//! Action 71: Flip a coin.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("flip-a-coin")
}
