//! Action 66: Read a QR code on the screen.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("read-a-qr-code-on-the-screen")
}
