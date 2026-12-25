//! Action 63: Split a bill.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("split-a-bill")
}
