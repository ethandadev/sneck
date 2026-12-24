//! Action 35: Quit an app.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("quit-an-app")
}
