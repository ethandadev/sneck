//! Action 78: Test my reaction time.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("test-my-reaction-time")
}
