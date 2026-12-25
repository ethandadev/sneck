//! Action 13: Encode or decode a URL.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("encode-or-decode-a-url")
}
