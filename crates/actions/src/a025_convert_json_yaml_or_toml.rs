//! Action 25: Convert JSON, YAML, or TOML.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("convert-json-yaml-or-toml")
}
