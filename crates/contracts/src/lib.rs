//! Types, traits and checks shared by every part of Sneck. Nothing here reads
//! a file, calls the system or opens a connection.
//!
//! `docs/interfaces.md` explains how the parts fit together and how to add to
//! them. The TypeScript in `packages/contracts` is written from this crate by
//! its test `wire`.

#![forbid(unsafe_code)]

pub mod action;
pub mod approval;
pub mod canonical;
pub mod capability;
pub mod clock;
pub mod message;
pub mod names;
pub mod outbound;
pub mod problem;
pub mod random;
pub mod settings;
pub mod storage;
pub mod system;
pub mod task;
pub mod tokens;
pub mod typescript;
pub mod value;
pub mod view;
