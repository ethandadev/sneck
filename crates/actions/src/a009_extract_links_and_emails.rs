//! Action 9: Extract links and emails.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("extract-links-and-emails")
}
