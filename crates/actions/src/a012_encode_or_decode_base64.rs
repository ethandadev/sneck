//! Action 12: Encode or decode Base64.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("encode-or-decode-base64")
}
