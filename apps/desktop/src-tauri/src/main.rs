#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

/// Prints the version and exits. The install scripts use it to prove that a new
/// copy can start on this computer before they replace the old one.
const PRINT_VERSION: &str = "--version";

/// Closes the copy that is already running, if there is one. The install scripts
/// use it so that the app can finish what it is saving.
const CLOSE_RUNNING_COPY: &str = "--quit";

fn main() {
    // Programs that Sneck opens start in this folder too. Windows locks it while
    // one of them runs, so in Sneck's own folder they would block every update.
    if let Some(home) = std::env::home_dir() {
        let _ = std::env::set_current_dir(home);
    }

    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let asked = |option: &str| arguments.iter().any(|argument| argument == option);

    if asked(PRINT_VERSION) {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let app = tauri::Builder::default()
        // The first plugin, so that a second copy stops before it does anything else.
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            if arguments
                .iter()
                .any(|argument| argument == CLOSE_RUNNING_COPY)
            {
                app.exit(0);
            } else if let Some(launcher) = app.get_webview_window("launcher") {
                let _ = launcher.show();
                let _ = launcher.set_focus();
            }
        }))
        .build(tauri::generate_context!())
        .expect("Sneck could not start");

    if asked(CLOSE_RUNNING_COPY) {
        // No other copy is running, or this process would have ended above.
        tauri_plugin_single_instance::destroy(&app);
        return;
    }
    app.run(|_, _| {});
}
