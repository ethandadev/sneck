//! One small trait per system capability, with macOS, Windows and fake
//! implementations.
//!
//! This is the only core crate that may contain unsafe code, because the
//! system interfaces need it.

pub mod glass;
#[cfg(target_os = "macos")]
pub mod macos;
