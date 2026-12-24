//! Action 99: Play a tiny trombone.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("play-a-tiny-trombone")
}
