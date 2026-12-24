//! Stands in for Sneck, for Node and for GitHub's gh in the tests of the install
//! scripts. Its own file name says which one it is.
//!
//! As Sneck it does what the file behavior.txt next to it says: a version,
//! then "crashes" (ends right after the start), "stays" (ignores --quit), "opens"
//! (starts another program that keeps running) or "slow" (takes a minute to answer
//! --version).
//! As Node it passes everything on to the Node that runs the tests.
//! As gh it refuses the commands that the file refused-by-gh names.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;
use std::{env, fs};

fn note(file: &Path, line: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

fn real_node() -> Command {
    Command::new(env::var_os("SNECK_TEST_NODE").expect("SNECK_TEST_NODE is not set"))
}

fn main() {
    let program = env::current_exe().unwrap();
    let arguments: Vec<String> = env::args().skip(1).collect();
    let name = program.file_stem().unwrap();
    if name == "node" {
        let status = real_node().args(arguments).status().unwrap();
        exit(status.code().unwrap_or(1));
    }

    let state =
        PathBuf::from(env::var_os("SNECK_TEST_STATE").expect("SNECK_TEST_STATE is not set"));
    if name == "gh" {
        note(&state.join("gh.log"), &arguments.join(" "));
        let refused = fs::read_to_string(state.join("refused-by-gh")).unwrap_or_default();
        if refused.split_whitespace().any(|word| word == arguments[1]) {
            eprintln!("gh says no");
            exit(1);
        }
        if arguments[1] == "verify" {
            let record = fs::read_to_string(arguments.last().unwrap()).unwrap();
            assert!(record.starts_with('{') && record.ends_with('}'));
        }
        return;
    }

    let behavior = fs::read_to_string(program.with_file_name("behavior.txt")).unwrap();
    let mut words = behavior.split_whitespace();
    let version = words.next().unwrap();
    let habit = words.next().unwrap_or("");
    note(&state.join("ran.log"), version);
    let quit = state.join("quit");
    match arguments.first().map(String::as_str) {
        Some("--version") => {
            for _ in 0..600 {
                if habit != "slow" || !state.exists() {
                    break;
                }
                sleep(Duration::from_millis(100));
            }
            println!("{version}");
        }
        Some("--quit") => fs::write(quit, "").unwrap(),
        _ => {
            let _ = fs::remove_file(&quit);
            if habit == "opens" {
                real_node()
                    .args([
                        "--eval",
                        "setInterval(() => fs.existsSync(process.argv[1]) || process.exit(), 200)",
                    ])
                    .arg(&state)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap();
            }
            let folder = env::current_dir().unwrap();
            let policy = env::var("PSExecutionPolicyPreference").unwrap_or_default();
            fs::write(
                state.join("inherited"),
                format!("{}\n{policy}", folder.display()),
            )
            .unwrap();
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
