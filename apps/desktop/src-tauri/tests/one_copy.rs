//! The install scripts depend on these two options, so they are tested on the
//! real program. On Linux the second test starts itself again inside a virtual
//! screen, because the program opens a window.

use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const SNECK: &str = env!("CARGO_BIN_EXE_sneck");

fn wait(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        sleep(Duration::from_millis(100));
    }
    None
}

fn on_a_virtual_screen() -> bool {
    if !cfg!(target_os = "linux") || std::env::var_os("SNECK_VIRTUAL_SCREEN").is_some() {
        return true;
    }
    let status = Command::new("xvfb-run")
        .args(["--auto-servernum", "dbus-run-session", "--"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "quit_closes_the_running_copy", "--nocapture"])
        .env("SNECK_VIRTUAL_SCREEN", "1")
        .status()
        .expect("xvfb-run is needed, see scripts/setup-linux.sh");
    assert!(status.success());
    false
}

#[test]
fn version_is_printed_without_starting_the_app() {
    let output = Command::new(SNECK).arg("--version").output().unwrap();
    assert!(output.status.success());
    let printed = String::from_utf8(output.stdout).unwrap();
    assert_eq!(printed.trim_end(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn quit_closes_the_running_copy() {
    if !on_a_virtual_screen() {
        return;
    }
    let start = |arguments: &[&str]| {
        Command::new(Path::new(SNECK))
            .args(arguments)
            .stdin(Stdio::null())
            .spawn()
            .unwrap()
    };

    let mut alone = start(&["--quit"]);
    let ended = wait(&mut alone, Duration::from_secs(30));
    assert!(ended.is_some_and(|status| status.success()), "{ended:?}");

    let mut first = start(&[]);
    assert_eq!(wait(&mut first, Duration::from_secs(8)), None);
    // Programs that Sneck opens start in this folder, and Windows locks it then. So it
    // must not be Sneck's own. Only Linux shows it without extra code.
    #[cfg(target_os = "linux")]
    assert_eq!(
        std::fs::read_link(format!("/proc/{}/cwd", first.id())).unwrap(),
        std::env::home_dir().unwrap().canonicalize().unwrap()
    );

    let mut second = start(&[]);
    let ended = wait(&mut second, Duration::from_secs(30));
    assert!(ended.is_some_and(|status| status.success()), "{ended:?}");
    assert_eq!(wait(&mut first, Duration::from_secs(1)), None);

    let mut quit = start(&["--quit"]);
    let ended = wait(&mut quit, Duration::from_secs(30));
    assert!(ended.is_some_and(|status| status.success()), "{ended:?}");
    let ended = wait(&mut first, Duration::from_secs(30));
    if ended.is_none() {
        first.kill().unwrap();
    }
    assert!(ended.is_some_and(|status| status.success()), "{ended:?}");
}
