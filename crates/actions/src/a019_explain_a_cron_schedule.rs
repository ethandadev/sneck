//! Action 19: Explain a cron schedule.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("explain-a-cron-schedule")
}
