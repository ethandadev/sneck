//! Between the launcher and its own windows. The windows draw and report what
//! the person did. They decide nothing and hold no secret.
//!
//! Not here yet: the preview of a file, and a dialog that saves one. They come
//! with the parts that need them.

pub mod app;
pub mod approval;
pub mod operation;
pub mod overlay;
pub mod search;
pub mod settings;
pub mod strip;
pub mod view;
pub mod window;

use super::Method;

/// One line for each file.
pub const AREAS: &[&[Method]] = &[
    app::METHODS,
    approval::METHODS,
    operation::METHODS,
    overlay::METHODS,
    search::METHODS,
    settings::METHODS,
    strip::METHODS,
    view::METHODS,
    window::METHODS,
];
