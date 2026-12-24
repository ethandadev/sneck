//! Action 18: Test a regular expression.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("test-a-regular-expression")
}
