//! Puts the interface of Sneck on the glass of macOS, over pictures that it
//! paints itself, and photographs the screen. Nothing of it is in the product.

use std::process::ExitCode;

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
fn main() -> ExitCode {
    mac::main()
}

#[cfg(not(target_os = "macos"))]
fn main() -> ExitCode {
    eprintln!("The glass is part of macOS, so there is nothing to see here.");
    ExitCode::FAILURE
}
