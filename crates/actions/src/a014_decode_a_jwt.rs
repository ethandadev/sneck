//! Action 14: Decode a JWT.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("decode-a-jwt")
}
