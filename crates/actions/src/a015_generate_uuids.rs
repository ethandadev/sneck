//! Action 15: Generate UUIDs.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("generate-uuids")
}
