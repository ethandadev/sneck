//! Action 65: Make a QR code.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("make-a-qr-code")
}
