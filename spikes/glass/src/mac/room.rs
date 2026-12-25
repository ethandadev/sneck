//! What the camera and the photographs of built-in apps share: the pictures that
//! lie behind a window, and a thread of its own for the work.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread::{self, sleep};
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use serde_json::{Value, json};
use sneck_contracts::capability::Theme;
use tauri::{ActivationPolicy, AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::system::{self, Change};
use super::{Problem, input, page, picture};

pub struct Room {
    app: AppHandle,
    stage: WebviewWindow,
    pub screen: CGSize,
    pub folder: PathBuf,
}

/// Opens the room and does the work in it. The windows live on the main thread, and
/// the work waits for them on another one.
pub fn enter(
    folder: PathBuf,
    minutes: u64,
    level: isize,
    work: impl FnOnce(&Room) -> Result<(), Problem> + Send + 'static,
) -> ExitCode {
    let app = tauri::Builder::default()
        .setup(move |app| {
            app.set_activation_policy(ActivationPolicy::Accessory);
            let mtm = MainThreadMarker::new().expect("Tauri starts on the main thread");
            println!("{:#}", system::describe(mtm));
            let room = Room::open(mtm, app.handle(), folder, level)?;
            let handle = app.handle().clone();
            thread::spawn(move || {
                let done = page::wait_for(&room.stage, "typeof globalThis.stage === 'object'")
                    .and_then(|()| work(&room));
                if let Err(problem) = &done {
                    eprintln!("It stopped: {problem}");
                }
                handle.exit(i32::from(done.is_err()));
            });
            // Nobody waits for a window that hangs.
            let handle = app.handle().clone();
            thread::spawn(move || {
                sleep(Duration::from_secs(minutes * 60));
                eprintln!("It took too long");
                handle.exit(2);
            });
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => ExitCode::from(app.run_return(|_, _| {}).unsigned_abs() as u8),
        Err(problem) => {
            eprintln!("The windows did not open: {problem}");
            ExitCode::FAILURE
        }
    }
}

impl Room {
    fn open(
        mtm: MainThreadMarker,
        app: &AppHandle,
        folder: PathBuf,
        level: isize,
    ) -> tauri::Result<Self> {
        fs::create_dir_all(&folder)?;
        let screen = NSScreen::screens(mtm)
            .firstObject()
            .map_or(CGSize::new(1024.0, 768.0), |screen| screen.frame().size);
        let stage = WebviewWindowBuilder::new(app, "stage", WebviewUrl::App("stage.html".into()))
            .title("What lies behind the glass")
            .decorations(false)
            .resizable(false)
            .focused(false)
            .position(0.0, 0.0)
            .inner_size(screen.width, screen.height)
            .build()?;
        let window = system::window(mtm, stage.ns_window()? as usize);
        window.setLevel(level);
        window.setIgnoresMouseEvents(true);
        Ok(Self {
            app: app.clone(),
            stage,
            screen,
            folder,
        })
    }

    /// Runs something on the main thread, where the windows live.
    pub fn main<T: Send + 'static>(
        &self,
        work: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
    ) -> Result<T, Problem> {
        let (sender, answer) = mpsc::channel();
        self.app.run_on_main_thread(move || {
            let mtm = MainThreadMarker::new().expect("this is the main thread");
            let _ = sender.send(work(mtm));
        })?;
        Ok(answer.recv_timeout(Duration::from_secs(60))?)
    }

    pub fn put_behind(&self, scene: &str) -> Result<(), Problem> {
        page::order(&self.stage, |order| {
            format!("stage.show('{scene}', {order})")
        })
    }

    /// Puts the pointer where it touches nothing.
    pub fn park(&self) {
        input::point(CGPoint::new(2.0, self.screen.height - 60.0));
    }

    /// Takes a part of the screen, and never more than there is.
    pub fn photo(&self, place: Option<CGRect>, file: &Path) -> Result<(), Problem> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let place = place.map(|CGRect { origin, size }| {
            let (left, top) = (origin.x.max(0.0).floor(), origin.y.max(0.0).floor());
            let right = (origin.x + size.width).min(self.screen.width).ceil();
            let bottom = (origin.y + size.height).min(self.screen.height).ceil();
            CGRect::new(
                CGPoint::new(left, top),
                CGSize::new((right - left).max(1.0), (bottom - top).max(1.0)),
            )
        });
        picture::take(place, file)
    }
}

/// Adds a line to a file.
pub fn note(file: &Path, value: &Value) -> Result<(), Problem> {
    let mut to = OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(to, "{value}")?;
    Ok(())
}

/// Turns the whole Mac light or dark. It says whether that was asked for.
pub fn turn(theme: Theme) -> Value {
    let done: Vec<_> = Change::Dark(theme == Theme::Dark)
        .ways()
        .iter()
        .map(|way| json!([way.name(), way.go()]))
        .collect();
    sleep(Duration::from_secs(3));
    Value::Array(done)
}
