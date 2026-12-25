//! Action 47: Merge PDFs.

use sneck_contracts::action::ActionHandlers;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("merge-pdfs")
}
