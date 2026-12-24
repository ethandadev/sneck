//! The test app for the one visit to a Mac and a Windows PC (docs/plan.md,
//! milestone 0). It is packaged and installed as Sneck itself, so that signing,
//! permissions and updates are tested with the real identity.
//!
//! - `visit` goes through the tests, and each test has a file of its own.
//! - `macos` and `windows` hold the native code, one small file per topic.
//! - `cards` holds every word the owner reads.

pub mod app;
pub mod borrowed;
pub mod cards;
pub mod clicks;
pub mod desk;
pub mod first;
pub mod guide;
pub mod keeper;
pub mod locked;
pub mod marks;
pub mod outcome;
pub mod plan;
pub mod programs;
pub mod reader;
pub mod rounds;
pub mod saved;
pub mod sleep;
pub mod update;
pub mod visit;

#[cfg(target_os = "macos")]
#[path = "macos/mod.rs"]
pub mod native;
#[cfg(windows)]
#[path = "windows/mod.rs"]
pub mod native;

#[cfg(any(target_os = "macos", windows))]
mod native_tests {
    pub mod check;
    pub mod hotkey;
    pub mod overlay;
    pub mod paste;
    pub mod reminder;
}
#[cfg(target_os = "macos")]
mod mac_tests {
    pub mod lock;
    pub mod update;
}

pub use app::main;
