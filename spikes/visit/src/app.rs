//! The program: its options, its windows and what the windows may ask for.

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

use crate::desk::Desk;
use crate::guide::{Answer, View};
use crate::saved::Store;
use crate::{keeper, visit};

pub const GUIDE: &str = "guide";
pub const LAUNCHER: &str = "launcher";

/// Prints the version. The install scripts start every new copy this way.
const PRINT_VERSION: &str = "--version";
/// Closes the copy that is running. The install scripts use it.
const CLOSE_RUNNING_COPY: &str = "--quit";
/// Runs what needs no person and no permission, prints the results and ends.
const CHECK: &str = "--check";

/// All windows need the same browser options, because they share one browser
/// process. These are the ones of Tauri, and the last one keeps Windows from
/// pausing a page that it takes for hidden.
#[cfg(windows)]
const BROWSER: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion";

/// Something that happened in a window or with the hotkey, for the test that is
/// waiting for it.
#[derive(Debug)]
pub enum Signal {
    /// A page has loaded.
    Ready(String),
    /// The hotkey was pressed, and this app or another one was in front.
    #[cfg(any(target_os = "macos", windows))]
    Hotkey {
        at: Instant,
        front: Option<crate::native::front::Front>,
    },
    /// The launcher is on the screen.
    Drawn {
        round: u32,
        at: Instant,
    },
    /// The text field of the launcher holds this.
    Typed {
        round: u32,
        text: String,
    },
    Entered {
        round: u32,
    },
    /// A click arrived in a window, in pixels of its page.
    Click {
        window: String,
        x: f64,
        y: f64,
    },
    Overlay(OverlayReport),
}

/// What a click-through window says about itself.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayReport {
    #[serde(skip)]
    pub window: String,
    pub width: f64,
    pub height: f64,
    pub ratio: f64,
    /// Whether the page was told that the owner wants less motion.
    pub reduced: bool,
    /// Whether something on the page moves.
    pub moves: bool,
}

pub struct Shared {
    pub view: Mutex<Option<View>>,
    pub answers: Sender<Answer>,
    pub signals: Sender<Signal>,
    /// Whether the hotkey opens the launcher now.
    pub armed: AtomicBool,
    pub round: AtomicU32,
}

impl Shared {
    pub fn view(&self) -> MutexGuard<'_, Option<View>> {
        self.view
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn signal(&self, signal: Signal) {
        // Without a test there is nobody to tell.
        let _ = self.signals.send(signal);
    }
}

#[tauri::command]
fn view(shared: State<'_, Shared>) -> Option<View> {
    shared.view().clone()
}

#[tauri::command]
fn answer(shared: State<'_, Shared>, answer: Answer) {
    // The guide thread is gone only when the app ends.
    let _ = shared.answers.send(answer);
}

/// Copies what the card shows. The window cannot name a text of its own.
#[tauri::command]
fn copy_exact(shared: State<'_, Shared>) -> bool {
    let exact = shared
        .view()
        .as_ref()
        .and_then(|view| view.card.exact.clone());
    exact.is_some_and(|text| copy(&text))
}

#[cfg(any(target_os = "macos", windows))]
fn copy(text: &str) -> bool {
    crate::native::clipboard::write(text)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn copy(_: &str) -> bool {
    false
}

#[tauri::command]
fn ready(window: WebviewWindow, shared: State<'_, Shared>) {
    shared.signal(Signal::Ready(window.label().to_owned()));
}

#[tauri::command]
fn drawn(shared: State<'_, Shared>, round: u32) {
    let at = Instant::now();
    shared.signal(Signal::Drawn { round, at });
}

#[tauri::command]
fn typed(shared: State<'_, Shared>, round: u32, text: String) {
    shared.signal(Signal::Typed { round, text });
}

#[tauri::command]
fn entered(shared: State<'_, Shared>, round: u32) {
    shared.signal(Signal::Entered { round });
}

#[tauri::command]
fn clicked(window: WebviewWindow, shared: State<'_, Shared>, x: f64, y: f64) {
    let window = window.label().to_owned();
    shared.signal(Signal::Click { window, x, y });
}

#[tauri::command]
fn overlay(window: WebviewWindow, shared: State<'_, Shared>, report: OverlayReport) {
    shared.signal(Signal::Overlay(OverlayReport {
        window: window.label().to_owned(),
        ..report
    }));
}

/// A hidden window that shows one of the screens in `ui`.
pub fn window<'a>(
    app: &'a AppHandle,
    label: &'a str,
    screen: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let page = WebviewUrl::App(format!("index.html#{screen}").into());
    let builder = WebviewWindowBuilder::new(app, label, page)
        .title("Sneck test")
        .visible(false)
        .background_throttling(BackgroundThrottlingPolicy::Disabled);
    #[cfg(windows)]
    let builder = builder.additional_browser_args(BROWSER);
    builder
}

/// Brings the guide to the front, after a test or when the owner opens Sneck again.
pub fn show_guide(app: &AppHandle) {
    let Some(guide) = app.get_webview_window(GUIDE) else {
        return;
    };
    // If the system refuses, the owner finds it behind the other window.
    let _ = guide.unminimize();
    let _ = guide.show();
    #[cfg(windows)]
    crate::native::panel::to_front(&guide);
    #[cfg(not(windows))]
    let _ = guide.set_focus();
}

/// Ends the app when the test thread ends, also if that was not planned. Otherwise
/// a window that covers the screen or the hotkey could stay without a guide.
struct EndsTheApp {
    app: AppHandle,
    code: i32,
}

impl Drop for EndsTheApp {
    fn drop(&mut self) {
        self.app.exit(self.code);
    }
}

/// Tells the windows that draw it that something changed.
pub fn tell<T: Serialize + Clone>(app: &AppHandle, window: &str, event: &str, what: T) {
    // It fails only if the window is gone, and then nobody waits for an answer.
    let _ = app.emit_to(window, event, what);
}

pub fn main() -> ExitCode {
    // What this app opens starts in the same folder. Windows locks that folder as
    // long, so it must not be the one that an update replaces.
    if let Some(home) = std::env::home_dir() {
        // If it fails, the app works, and only an update may have to wait.
        let _ = std::env::set_current_dir(home);
    }
    let options: Vec<_> = std::env::args_os().skip(1).collect();
    let asked = |option: &str| options.iter().any(|given| given == option);
    let context = tauri::generate_context!();

    if asked(PRINT_VERSION) {
        println!("{}", context.package_info().version);
        return ExitCode::SUCCESS;
    }
    if asked(keeper::KEEP) {
        keep_clipboard();
        return ExitCode::SUCCESS;
    }

    let (answers, given) = mpsc::channel();
    let (signals, received) = mpsc::channel();
    let app = tauri::Builder::default()
        // The first plugin, so that a second copy stops before it does anything else.
        .plugin(tauri_plugin_single_instance::init(|app, options, _| {
            if options.iter().any(|option| option == CLOSE_RUNNING_COPY) {
                app.exit(0);
            } else {
                show_guide(app);
            }
        }))
        .manage(Shared {
            view: Mutex::default(),
            answers,
            signals,
            armed: AtomicBool::new(false),
            round: AtomicU32::new(0),
        })
        .invoke_handler(tauri::generate_handler![
            view, answer, copy_exact, ready, drawn, typed, entered, clicked, overlay
        ])
        .build(context)
        .expect("the test app could not start");

    if asked(CLOSE_RUNNING_COPY) {
        // No other copy is running, or this process would have ended above.
        tauri_plugin_single_instance::destroy(&app);
        return ExitCode::SUCCESS;
    }

    let check = asked(CHECK);
    #[cfg(any(target_os = "macos", windows))]
    if !check {
        crate::native::reminder::show_always();
    }
    let mut waiting = Some((given, received));
    let code = app.run_return(move |handle, event| {
        match event {
            RunEvent::Ready => {}
            // Without the guide nobody can go on or stop a test. The hidden launcher
            // would keep the app alive. When it ends, the system takes the windows and
            // the hotkey away, and the keeper puts the clipboard back. No test covers
            // this line, only the last step of docs/manual-checks/milestone-0.md.
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::Destroyed,
                ..
            } if label == GUIDE => return handle.exit(0),
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => return show_guide(handle),
            _ => return,
        }
        let Some((given, received)) = waiting.take() else {
            return;
        };
        let handle = handle.clone();
        // The tests wait a lot, and the main thread has to draw the windows.
        thread::spawn(move || {
            let mut end = EndsTheApp {
                app: handle.clone(),
                code: 1,
            };
            let paths = handle.path();
            let (Ok(data), Ok(home)) = (paths.app_local_data_dir(), paths.home_dir()) else {
                eprintln!("the folders of this account could not be found");
                return;
            };
            let store = Store::new(data.join("visit"), &home);
            let desk = Desk::new(handle.clone(), given, received, store);
            if check {
                end.code = run_check(desk);
            } else {
                visit::run(desk);
            }
        });
    });
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

#[cfg(any(target_os = "macos", windows))]
fn keep_clipboard() {
    let mut kept = crate::native::clipboard::Kept::default();
    keeper::keep(&mut kept, std::io::stdin().lock(), std::io::stdout());
}

/// Refuses, so the caller does not touch the clipboard.
#[cfg(not(any(target_os = "macos", windows)))]
fn keep_clipboard() {
    println!("cannot {}", keeper::Refused::NoKeeper.word());
}

#[cfg(any(target_os = "macos", windows))]
fn run_check(desk: Desk) -> i32 {
    crate::native_tests::check::run(desk)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn run_check(_: Desk) -> i32 {
    eprintln!("the check needs macOS or Windows");
    1
}

impl Shared {
    pub fn arm(&self, round: Option<u32>) {
        self.round
            .store(round.unwrap_or_default(), Ordering::SeqCst);
        self.armed.store(round.is_some(), Ordering::SeqCst);
    }
}
