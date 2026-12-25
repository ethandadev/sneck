//! Action 88: Play meeting bingo.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("play-meeting-bingo")
}
