//! Action 32: Mute or unmute the microphone.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("mute-or-unmute-the-microphone")
}
