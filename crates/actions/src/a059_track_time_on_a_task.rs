//! Action 59: Track time on a task.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("track-time-on-a-task")
}
