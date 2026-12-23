//! Between the launcher and the extension builder, a process that builds one
//! extension and ends. It opens no connection: the launcher has already put
//! every file it needs into the source folder.

pub mod build;

use super::Method;

/// One line for each file.
pub const AREAS: &[&[Method]] = &[build::METHODS];
