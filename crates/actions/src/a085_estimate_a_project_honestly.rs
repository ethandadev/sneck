//! Action 85: Estimate a project honestly.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("estimate-a-project-honestly")
}
