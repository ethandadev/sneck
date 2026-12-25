//! Action 75: Play rock, paper, scissors.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("play-rock-paper-scissors")
}
