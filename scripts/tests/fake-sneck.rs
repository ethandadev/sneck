//! Stands in for Sneck and for Node in the tests of the install scripts.
//!
//! As Sneck it does what the file behavior.txt next to it says: a version,
//! then "crashes" (ends right after the start) or "stays" (ignores --quit).
//! As Node it passes everything on to the Node that runs the tests.

use std::path::PathBuf;
use std::process::{exit, Command};
use std::thread::sleep;
use std::time::Duration;
use std::{env, fs};

fn main() {
    let program = env::current_exe().unwrap();
    let arguments: Vec<String> = env::args().skip(1).collect();
    if program.file_stem().unwrap() == "node" {
        let node = env::var_os("SNECK_TEST_NODE").expect("SNECK_TEST_NODE is not set");
        let status = Command::new(node).args(arguments).status().unwrap();
        exit(status.code().unwrap_or(1));
    }

    let behavior = fs::read_to_string(program.with_file_name("behavior.txt")).unwrap();
    let mut words = behavior.split_whitespace();
    let version = words.next().unwrap();
    let habit = words.next().unwrap_or("");
    let state =
        PathBuf::from(env::var_os("SNECK_TEST_STATE").expect("SNECK_TEST_STATE is not set"));
    let quit = state.join("quit");
    match arguments.first().map(String::as_str) {
        Some("--version") => println!("{version}"),
        Some("--quit") => fs::write(quit, "").unwrap(),
        _ => {
            let _ = fs::remove_file(&quit);
            fs::write(state.join("started"), version).unwrap();
            // It also ends when a test removes its folder, or after two minutes.
            for _ in 0..1200 {
                let asked = quit.exists() && habit != "stays";
                if habit == "crashes" || asked || !state.exists() {
                    break;
                }
                sleep(Duration::from_millis(100));
            }
        }
    }
}
