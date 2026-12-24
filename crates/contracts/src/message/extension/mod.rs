//! Between the launcher and one extension process. The process runs one command,
//! and the channel is private to it, because extensions print to standard
//! output.
//!
//! Not here yet: the question a tool may ask before it runs (`tool.ask`),
//! `AI.ask`, sign-in, menu bar commands and window moves. They come with the
//! milestones that need them.

pub mod apps;
pub mod clipboard;
pub mod command;
pub mod files;
pub mod offer;
pub mod storage;
pub mod view;
pub mod window;

use super::Method;

/// One line for each file.
pub const AREAS: &[&[Method]] = &[
    apps::METHODS,
    clipboard::METHODS,
    command::METHODS,
    files::METHODS,
    offer::METHODS,
    storage::METHODS,
    view::METHODS,
    window::METHODS,
];
