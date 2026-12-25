mod input;
mod other;
mod page;
mod picture;
mod system;
mod thrown;

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSFloatingWindowLevel, NSScreen, NSWindow, NSWorkspace};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_quartz_core::CATransaction;
use serde_json::{Value, json};
use sneck_contracts::capability::{Appearance, Look, Material, Theme};
use sneck_platform::glass::{self, Glass, WindowHandle};
use sneck_platform::macos::MacAppearance;
use tauri::{
    ActivationPolicy, AppHandle, LogicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use input::Key;
use other::Other;
use picture::{AROUND, Glimpse, Numbers};
use system::window;

type Problem = Box<dyn std::error::Error + Send + Sync>;

/// The size of the launcher in points.
const WIDE: f64 = 832.0;
const HIGH: f64 = 512.0;

/// Long enough for the glass to get used to what is new behind it.
const REST: Duration = Duration::from_millis(700);

/// Every set runs in a process of its own, so that one that fails does not take
/// the others with it. The set "abort" ends without warning on purpose, between
/// the note and the first drawing, and the next two find what it left.
/// Nothing is measured after "abort", because macOS then shows a dialog about it.
const SETS: [&str; 11] = [
    "open", "change", "panel", "strip", "life", "plain", "unused", "timing", "abort", "stopped",
    "again",
];

const THEMES: [Theme; 2] = [Theme::Dark, Theme::Light];
const STAGES: [&str; 5] = ["bright", "dark", "white", "black", "text"];

pub fn main() -> ExitCode {
    let mut folder = std::env::temp_dir().join("sneck-glass");
    let mut set = None;
    let mut sharp = false;
    let mut other = None;
    let mut full = false;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match (argument.as_str(), &mut arguments) {
            ("--out", rest) => folder = rest.next().map_or(folder, PathBuf::from),
            ("--set", rest) => set = rest.next(),
            ("--sharp", _) => sharp = true,
            ("--other", rest) => other = rest.next().map(PathBuf::from),
            ("--full", _) => full = true,
            _ => {
                eprintln!("usage: sneck-glass [--out FOLDER] [--set NAME] [--sharp]");
                eprintln!("sets: {}, system", SETS.join(", "));
                return ExitCode::from(64);
            }
        }
    }
    if let Some(file) = other {
        return other::main(file, full);
    }
    if let Err(problem) = fs::create_dir_all(folder.join("data")) {
        eprintln!("{}: {problem}", folder.display());
        return ExitCode::FAILURE;
    }
    match set {
        Some(set) => run(set, folder, sharp),
        None => run_all(&folder, sharp),
    }
}

fn run_all(folder: &Path, sharp: bool) -> ExitCode {
    let mut failed = Vec::new();
    for set in SETS {
        let done = std::env::current_exe().and_then(|program| {
            let mut command = Command::new(program);
            command.arg("--out").arg(folder).args(["--set", set]);
            if sharp {
                command.arg("--sharp");
            }
            command.status()
        });
        println!("{set}: {done:?}");
        let ends_well = set != "abort";
        if !done.is_ok_and(|done| done.success() == ends_well) {
            failed.push(set);
        }
    }
    println!("The pictures are in {}", folder.display());
    if failed.is_empty() {
        return ExitCode::SUCCESS;
    }
    println!("These sets failed: {}", failed.join(", "));
    ExitCode::FAILURE
}

fn run(set: String, folder: PathBuf, sharp: bool) -> ExitCode {
    let start = Instant::now();
    thrown::say_it();
    if sharp {
        println!("{set}: two pixels per point: {:?}", system::sharpen());
    }
    let app = tauri::Builder::default()
        .setup(move |app| {
            // The product has its icon in the menu bar and not in the Dock.
            app.set_activation_policy(ActivationPolicy::Accessory);
            let desk = Desk::open(app.handle(), set, folder, start)?;
            let handle = app.handle().clone();
            thread::spawn(move || {
                let name = desk.set.clone();
                let done = desk.work().and_then(|()| match thrown::how_many() {
                    0 => Ok(()),
                    many => Err(format!("the system threw {many} exceptions").into()),
                });
                if let Err(problem) = &done {
                    eprintln!("{name}: {problem}");
                }
                handle.exit(i32::from(done.is_err()));
            });
            // Nobody waits for a window that hangs.
            let handle = app.handle().clone();
            thread::spawn(move || {
                sleep(Duration::from_secs(400));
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

struct Desk {
    app: AppHandle,
    launcher: WebviewWindow,
    stage: WebviewWindow,
    handle: WindowHandle,
    /// The two windows as numbers, because a pointer may not leave its thread.
    windows: [usize; 2],
    glass: Arc<Glass>,
    /// The page shows the interface, or nothing but its ground.
    words: Arc<AtomicBool>,
    set: String,
    folder: PathBuf,
    start: Instant,
}

impl Desk {
    fn open(app: &AppHandle, set: String, folder: PathBuf, start: Instant) -> tauri::Result<Self> {
        let mtm = MainThreadMarker::new().expect("Tauri opens windows on the main thread");
        let screen =
            NSScreen::mainScreen(mtm).map_or(CGSize::new(1280.0, 800.0), |s| s.frame().size);
        let stage = WebviewWindowBuilder::new(app, "stage", WebviewUrl::App("stage.html".into()))
            .title("What lies behind the glass")
            .decorations(false)
            .resizable(false)
            .position(0.0, 0.0)
            .inner_size(screen.width, screen.height)
            .build()?;

        // From here on it is what the product does.
        let glass = Glass::start(&folder.join("data"), true);
        let address = "launcher.html?scene=search/usual";
        let launcher = WebviewWindowBuilder::new(app, "launcher", WebviewUrl::App(address.into()))
            .title("Sneck on glass")
            .decorations(false)
            .resizable(false)
            .visible(false)
            .focused(false)
            .position(
                ((screen.width - WIDE) / 2.0).round(),
                ((screen.height - HIGH) / 2.0).round(),
            )
            .inner_size(WIDE, HIGH)
            .transparent(glass::can_draw())
            .build()?;
        let handle = WindowHandle::new(launcher.ns_window()?);
        let windows = [launcher.ns_window()? as usize, stage.ns_window()? as usize];
        println!("{set}: glass is possible: {}", glass::can_draw());
        println!(
            "{set}: before the panel: {}",
            system::classes(&window(mtm, windows[0]))
        );
        println!(
            "{set}: before the panel: {}",
            system::observers(&window(mtm, windows[0]))
        );
        println!("{set}: the panel: {:?}", glass.prepare(handle));
        println!(
            "{set}: after the panel: {}",
            system::classes(&window(mtm, windows[0]))
        );
        println!(
            "{set}: after the panel: {}",
            system::observers(&window(mtm, windows[0]))
        );

        window(mtm, windows[1]).setLevel(NSFloatingWindowLevel - 1);
        Ok(Self {
            app: app.clone(),
            launcher,
            stage,
            handle,
            windows,
            glass: Arc::new(glass),
            words: Arc::new(AtomicBool::new(true)),
            set,
            folder,
            start,
        })
    }

    /// Runs something on the main thread, where the windows live.
    fn main<T: Send + 'static>(
        &self,
        work: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
    ) -> Result<T, Problem> {
        let (sender, answer) = mpsc::channel();
        self.app.run_on_main_thread(move || {
            let mtm = MainThreadMarker::new().expect("this is the main thread");
            let _ = sender.send(work(mtm));
        })?;
        Ok(answer.recv_timeout(Duration::from_secs(20))?)
    }

    /// Runs something with the launcher's window on the main thread.
    fn with_window<T: Send + 'static>(
        &self,
        work: impl FnOnce(MainThreadMarker, &NSWindow) -> T + Send + 'static,
    ) -> Result<T, Problem> {
        let [launcher, _] = self.windows;
        self.main(move |mtm| work(mtm, &window(mtm, launcher)))
    }

    fn work(&self) -> Result<(), Problem> {
        page::wait_for(&self.stage, "typeof globalThis.stage === 'object'")?;
        self.wait_for_page()?;
        println!(
            "{}: both pages are ready after {:?}",
            self.set,
            self.start.elapsed()
        );
        match self.set.as_str() {
            "open" => self.open_often(),
            "change" => self.change_while_open(),
            "panel" => self.panel(),
            "strip" => self.strip(),
            "life" => self.life(),
            "plain" => self.close(false),
            "unused" => self.close(true),
            "abort" => self.abort(),
            "stopped" => self.stopped(),
            "again" => self.again(),
            "timing" => self.timing(),
            "system" => self.system(),
            other => Err(format!("there is no set called {other}").into()),
        }
    }

    fn wait_for_page(&self) -> Result<(), Problem> {
        page::wait_for(
            &self.launcher,
            "typeof globalThis.glass === 'object' && document.querySelector('.rows') !== null",
        )?;
        page::order(&self.launcher, |order| {
            format!("glass.press(['ArrowDown', 'ArrowDown', 'ArrowDown'], {order})")
        })
    }

    /// Adds a line to a file of the set.
    fn note(&self, value: &Value) -> Result<(), Problem> {
        let path = self.folder.join(format!("{}.jsonl", self.set));
        let mut file: File = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{value}")?;
        println!("{}: {value}", self.set);
        Ok(())
    }

    fn put_behind(&self, stage: &str) -> Result<(), Problem> {
        page::order(&self.stage, |order| {
            format!("stage.show('{stage}', {order})")
        })
    }

    /// What the system says right now, with the theme that the person would have
    /// chosen for Sneck.
    fn now(theme: Theme) -> Look {
        let now = MacAppearance.look().expect("macOS always answers");
        Look { theme, ..now }
    }

    /// Opens the launcher the way the product does, and waits until it rests.
    fn open_window(&self, theme: Theme) -> Result<Look, Problem> {
        self.give(move |glass, window, tell| glass.open(window, Self::now(theme), tell))
    }

    fn change(&self, theme: Theme) -> Result<Look, Problem> {
        self.give(move |glass, window, tell| glass.change(window, Self::now(theme), tell))
    }

    fn give(
        &self,
        how: impl FnOnce(&Glass, WindowHandle, &mut dyn FnMut(Look)) -> Given + Send + 'static,
    ) -> Result<Look, Problem> {
        let (glass, launcher, window) =
            (Arc::clone(&self.glass), self.launcher.clone(), self.handle);
        let words = self.words.load(Ordering::Relaxed);
        let (look, order) = self.main(move |_| {
            let mut order = 0;
            let look = how(&glass, window, &mut |look| {
                order = page::tell(&launcher, look, words);
            });
            (look, order)
        })?;
        page::wait_until_drawn(&self.launcher, order)?;
        sleep(REST);
        Ok(look?)
    }

    fn hide(&self) -> Result<(), Problem> {
        let (glass, window) = (Arc::clone(&self.glass), self.handle);
        Ok(self.main(move |_| glass.hide(window))??)
    }

    fn noted(&self) -> bool {
        self.folder.join("data/glass-not-drawn-yet.txt").exists()
    }

    fn facts(&self) -> Result<Value, Problem> {
        let mut facts = self.with_window(system::facts)?;
        facts["noted"] = json!(self.noted());
        Ok(facts)
    }

    /// The launcher and a little around it, counted from the upper left corner of
    /// the screen.
    fn place(&self) -> Result<CGRect, Problem> {
        self.with_window(system::place)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{}-{name}.png", self.set))
    }

    fn photo(&self, name: &str) -> Result<Numbers, Problem> {
        let file = self.file(name);
        picture::take(Some(self.place()?), &file)?;
        let numbers = picture::measure(&file)?;
        self.note(&json!({
            "picture": name, "middle": numbers.middle, "corner": numbers.corner,
            "rim": numbers.rim, "facts": self.facts()?,
        }))?;
        Ok(numbers)
    }

    /// Opens ten times, and then over every ground, with glass and without.
    fn open_often(&self) -> Result<(), Problem> {
        self.main(|mtm| println!("{:#}", system::describe(mtm)))?;
        self.put_behind("bright")?;
        for round in 1..=10 {
            let look = self.open_window(Theme::Dark)?;
            if look.material != Material::Glass {
                return Err("there is no glass".into());
            }
            self.photo(&format!("time-{round:02}"))?;
            self.hide()?;
            sleep(Duration::from_millis(200));
        }
        for glass in [true, false] {
            self.switch(glass)?;
            for theme in THEMES {
                for stage in STAGES {
                    self.put_behind(stage)?;
                    self.open_window(theme)?;
                    let kind = if glass { "glass" } else { "solid" };
                    self.photo(&format!("{}-{kind}-{stage}", word(theme)))?;
                    self.hide()?;
                }
            }
        }
        // The material without the page, to compare with the first measurements.
        self.switch(true)?;
        self.words.store(false, Ordering::Relaxed);
        for theme in THEMES {
            for stage in ["white", "black"] {
                self.put_behind(stage)?;
                self.open_window(theme)?;
                self.photo(&format!("{}-bare-{stage}", word(theme)))?;
                self.hide()?;
            }
        }
        Ok(())
    }

    fn switch(&self, wanted: bool) -> Result<(), Problem> {
        let glass = Arc::clone(&self.glass);
        self.main(move |_| glass.switch(wanted))
    }

    fn change_while_open(&self) -> Result<(), Problem> {
        let [_, stage] = self.windows;
        self.put_behind("bright")?;
        let plain = self.main(move |mtm| system::facts(mtm, &window(mtm, stage)))?;
        self.note(&json!({ "a plain window of Tauri": plain }))?;
        for theme in THEMES {
            let name = |what: &str| format!("{}-{what}", word(theme));
            self.switch(false)?;
            self.open_window(theme)?;
            self.photo(&name("1-solid"))?;
            self.switch(true)?;
            self.change(theme)?;
            self.photo(&name("2-glass"))?;
            self.switch(false)?;
            self.change(theme)?;
            self.photo(&name("3-solid-again"))?;
            self.switch(true)?;
            self.change(theme)?;
            self.photo(&name("4-glass-again"))?;
            for (one, two) in [("1-solid", "3-solid-again"), ("2-glass", "4-glass-again")] {
                let apart = picture::compare(&self.file(&name(one)), &self.file(&name(two)))?;
                self.note(&json!({ "compared": [name(one), name(two)], "apart": apart }))?;
            }
            // The page has not heard yet that the glass is gone, so it is clear.
            self.switch(false)?;
            let (glass, handle) = (Arc::clone(&self.glass), self.handle);
            self.main(move |_| glass.change(handle, Self::now(theme), |_| {}))??;
            sleep(REST);
            self.photo(&name("5-late-page"))?;
            self.hide()?;
        }
        // Glass that is there already takes the other theme.
        self.switch(true)?;
        self.open_window(Theme::Dark)?;
        self.change(Theme::Light)?;
        self.photo("light-6-was-dark")?;
        self.hide()
    }

    /// Who is in front, who has the keyboard and what was typed where.
    fn who(&self, other: &Other) -> Result<Value, Problem> {
        let mut who = self.facts()?;
        let front = self.main(|_| {
            NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|app| app.processIdentifier())
        })?;
        // The other app writes about itself ten times a second.
        sleep(Duration::from_millis(250));
        who["the other app is in front"] =
            json!(front.is_some_and(|front| front.unsigned_abs() == other.number()));
        who["the other app"] = other.state();
        who["the page has the keyboard"] = json!(page::ask(&self.launcher, "document.hasFocus()")?);
        let words = "document.querySelector('.search-field').value";
        who["words in the launcher"] = json!(page::ask(&self.launcher, words)?);
        Ok(who)
    }

    fn step(&self, what: &str, other: &Other) -> Result<Value, Problem> {
        let who = self.who(other)?;
        self.note(&json!({ "step": what, "who": who }))?;
        Ok(who)
    }

    /// Another app is in front, once in a window and once in full screen.
    fn panel(&self) -> Result<(), Problem> {
        let [_, stage] = self.windows;
        self.main(move |mtm| window(mtm, stage).orderOut(None))?;
        println!("panel: keys may be sent: {}", input::is_allowed());
        for full in [false, true] {
            let name = |what: &str| format!("{}-{what}", if full { "full" } else { "window" });
            let other = Other::start(&self.folder, full)?;
            input::press(Key::X);
            self.step(&name("0 typed x before"), &other)?;

            let look = self.open_window(Theme::Dark)?;
            self.step(&name("1 opened"), &other)?;
            self.photo(&name("1-opened"))?;
            picture::take(None, &self.file(&name("1-screen")))?;
            input::press(Key::A);
            self.step(&name("2 typed a"), &other)?;

            // An empty place beside the sentence under the search field.
            let place = self.place()?.origin;
            input::click(CGPoint::new(
                place.x + AROUND + 600.0,
                place.y + AROUND + 100.0,
            ));
            self.step(&name("3 clicked on the launcher"), &other)?;
            input::press(Key::Escape);
            self.step(&name("4 pressed Esc"), &other)?;
            self.photo(&name("4-after-esc"))?;

            // Beside the launcher, on the other app.
            input::click(CGPoint::new(place.x + 10.0, place.y + 200.0));
            self.step(&name("5 clicked beside it"), &other)?;
            self.photo(&name("5-without-keyboard"))?;

            // The other way around: open it again, and hide it.
            self.hide()?;
            self.open_window(look.theme)?;
            self.hide()?;
            sleep(Duration::from_millis(600));
            input::press(Key::B);
            self.step(&name("6 hidden, typed b"), &other)?;
            if full {
                continue;
            }

            // Without the undocumented call that the product makes.
            self.open_window(look.theme)?;
            self.with_window(|_, window| system::set_prevents_activation(window, false))?;
            input::click(CGPoint::new(
                place.x + AROUND + 600.0,
                place.y + AROUND + 100.0,
            ));
            self.step(&name("7 clicked without the call"), &other)?;

            // Sneck became the active app in some way, and no other window of it is
            // there.
            self.main(|mtm| {
                #[expect(deprecated, reason = "the newer one asks, and may be refused")]
                NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
            })?;
            sleep(Duration::from_millis(600));
            self.step(&name("8 made Sneck active"), &other)?;
            self.hide()?;
            sleep(Duration::from_secs(1));
            input::press(Key::C);
            self.step(&name("9 hidden, typed c"), &other)?;

            // The whole app was hidden before.
            self.main(|mtm| NSApplication::sharedApplication(mtm).hide(None))?;
            sleep(Duration::from_millis(600));
            self.open_window(look.theme)?;
            self.step(&name("10 opened while Sneck was hidden"), &other)?;
            self.photo(&name("10-app-was-hidden"))?;
            self.hide()?;
        }
        Ok(())
    }

    /// The strip of a message, over another app that goes on typing.
    fn strip(&self) -> Result<(), Problem> {
        const HIGH: f64 = 48.0;
        let [_, stage] = self.windows;
        self.main(move |mtm| window(mtm, stage).orderOut(None))?;
        let screen = self.main(|mtm| NSScreen::mainScreen(mtm).map(|s| s.frame().size))?;
        let screen = screen.ok_or("there is no screen")?;
        let address = WebviewUrl::App("strip.html".into());
        let strip = WebviewWindowBuilder::new(&self.app, "strip", address)
            .decorations(false)
            .resizable(false)
            .visible(false)
            .focused(false)
            .focusable(false)
            .accept_first_mouse(true)
            .position(
                ((screen.width - 360.0) / 2.0).round(),
                screen.height - 200.0,
            )
            .inner_size(360.0, HIGH)
            .transparent(glass::can_draw())
            .build()?;
        page::wait_for(&strip, "globalThis.presses === 0")?;
        let made = strip.clone();
        let (handle, number) = self.main(move |_| {
            made.ns_window()
                .map(|window| (WindowHandle::new(window), window as usize))
        })??;
        let glass = Arc::clone(&self.glass);
        let ready = self.main(move |_| glass.prepare(handle))?;
        println!("strip: the panel: {ready:?}");

        let other = Other::start(&self.folder, false)?;
        let step = |what: &str| -> Result<(), Problem> {
            // The other app writes about itself ten times a second.
            sleep(Duration::from_millis(250));
            self.note(&json!({
                "step": what,
                "strip": self.main(move |mtm| system::facts(mtm, &window(mtm, number)))?,
                "presses": page::ask(&strip, "presses")?,
                "the other app": other.state(),
            }))
        };
        input::press(Key::X);
        step("0 typed x before")?;
        let glass = Arc::clone(&self.glass);
        self.main(move |_| glass.open(handle, Self::now(Theme::Dark), |_| {}))??;
        sleep(REST);
        input::press(Key::A);
        step("1 opened, typed a")?;
        let place = self.main(move |mtm| system::place(mtm, &window(mtm, number)))?;
        picture::take(Some(place), &self.file("1-opened"))?;

        // The button at the right end.
        input::click(CGPoint::new(
            place.origin.x + AROUND + 320.0,
            place.origin.y + AROUND + HIGH / 2.0,
        ));
        input::press(Key::B);
        step("2 clicked its button, typed b")?;

        // The launcher opens and hides while the strip is still there.
        self.open_window(Theme::Dark)?;
        step("3 the launcher is open as well")?;
        picture::take(None, &self.file("3-both"))?;
        self.hide()?;
        sleep(Duration::from_millis(600));
        input::press(Key::C);
        step("4 the launcher is hidden, typed c")?;
        let glass = Arc::clone(&self.glass);
        self.main(move |_| glass.hide(handle))??;
        input::press(Key::X);
        step("5 hidden, typed x")?;

        // A small glass is not as dark or as light as a big one. This is the glass
        // alone, which the page has to be readable on.
        drop(other);
        self.main(move |mtm| window(mtm, stage).orderFrontRegardless())?;
        page::ask(
            &strip,
            "document.querySelector('main').style.visibility = 'hidden'",
        )?;
        for theme in THEMES {
            for behind in ["white", "black"] {
                self.put_behind(behind)?;
                let glass = Arc::clone(&self.glass);
                self.main(move |_| glass.open(handle, Self::now(theme), |_| {}))??;
                sleep(REST);
                let name = format!("{}-bare-{behind}", word(theme));
                let file = self.file(&name);
                picture::take(Some(place), &file)?;
                self.note(&json!({ "bare": name, "glass": picture::middle(&file)? }))?;
                let glass = Arc::clone(&self.glass);
                self.main(move |_| glass.hide(handle))??;
            }
        }
        Ok(())
    }

    /// The page loads again, the screen changes, and the window closes.
    fn life(&self) -> Result<(), Problem> {
        self.put_behind("bright")?;
        self.open_window(Theme::Dark)?;
        self.photo("1-open")?;
        self.launcher.eval("location.reload()")?;
        for wait in 1..=3 {
            sleep(Duration::from_millis(60));
            picture::take(
                Some(self.place()?),
                &self.file(&format!("2-loading-{wait}")),
            )?;
        }
        self.wait_for_page()?;
        self.change(Theme::Dark)?;
        self.photo("3-loaded-again")?;

        // The window gets another height, as it does between glass and solid. Then a
        // function of Tauri puts the style of a plain window back.
        self.launcher
            .set_size(LogicalSize::new(WIDE, HIGH + 16.0))?;
        sleep(REST);
        picture::take(Some(self.place()?), &self.file("3-higher"))?;
        self.note(&json!({ "higher": self.facts()?, "at": format!("{:?}", self.place()?) }))?;
        self.launcher.set_size(LogicalSize::new(WIDE, HIGH))?;
        self.note(&json!({ "as before": format!("{:?}", self.place()?) }))?;
        self.launcher.set_resizable(true)?;
        self.launcher.set_resizable(false)?;
        self.note(&json!({ "after another style": self.facts()? }))?;
        self.hide()?;
        self.open_window(Theme::Dark)?;
        self.photo("3-style-again")?;

        let place = self.main(|_| system::coarsen())?;
        sleep(Duration::from_secs(3));
        self.note(&json!({ "the screen now has": place }))?;
        picture::take(None, &self.file("4-other-screen"))?;
        self.note(&json!({ "on another screen": self.facts()? }))?;
        self.main(|_| system::sharpen())?;
        sleep(Duration::from_secs(3));
        self.photo("5-first-screen-again")?;

        // Off the main thread nothing happens but an answer.
        let tell = |_: Look| {};
        let off = self.glass.open(self.handle, Self::now(Theme::Dark), tell);
        self.note(&json!({ "called on another thread": format!("{off:?}") }))?;

        let observed = self.with_window(|_, launcher| system::observers(launcher))?;
        self.note(&json!({ "before it closes": observed }))?;
        self.launcher.destroy()?;
        sleep(Duration::from_secs(1));
        let (glass, gone) = (Arc::clone(&self.glass), self.handle);
        let answers = self.main(move |_| {
            [
                format!("{:?}", glass.open(gone, Self::now(Theme::Dark), tell)),
                format!("{:?}", glass.change(gone, Self::now(Theme::Dark), tell)),
                format!("{:?}", glass.hide(gone)),
                format!("{:?}", glass.prepare(gone)),
            ]
        })?;
        self.note(&json!({ "after the window was closed": answers }))?;
        sleep(Duration::from_secs(1));
        self.note(&json!({ "still running": true, "noted": self.noted() }))
    }

    /// Ends like a program that AppKit ended while it drew: nothing cleans up.
    fn abort(&self) -> Result<(), Problem> {
        let (glass, window, file) = (
            Arc::clone(&self.glass),
            self.handle,
            self.folder.join("data"),
        );
        self.main(move |_| {
            let look = glass.open(window, Self::now(Theme::Dark), |_| {});
            let files: Vec<_> = fs::read_dir(file)
                .into_iter()
                .flatten()
                .flatten()
                .map(|file| file.file_name())
                .collect();
            println!("abort: {look:?}, in the data folder: {files:?}");
            std::process::abort();
        })
    }

    /// The start after that: solid, and it says why.
    fn stopped(&self) -> Result<(), Problem> {
        self.note(&json!({ "noted at the start": self.noted() }))?;
        self.put_behind("bright")?;
        let look = self.open_window(Theme::Dark)?;
        let glass = Arc::clone(&self.glass);
        let said = self.main(move |_| [glass.message(), glass.message()])?;
        self.note(&json!({ "material": look.material, "said": said }))?;
        self.photo("1-after-the-crash")?;
        if look.material != Material::Solid || said[0].is_none() || said[1].is_some() {
            return Err("it should be solid and say why, once".into());
        }
        // The launcher switches the setting off, and the person switches it on.
        self.switch(false)?;
        self.note(&json!({ "noted after switching it off": self.noted() }))?;
        self.switch(true)?;
        let look = self.change(Theme::Dark)?;
        self.photo("2-tried-again")?;
        if look.material != Material::Glass || self.noted() {
            return Err("trying again should bring the glass back".into());
        }
        Ok(())
    }

    /// And the next one, which knows nothing of it any more.
    fn again(&self) -> Result<(), Problem> {
        self.put_behind("bright")?;
        let look = self.open_window(Theme::Dark)?;
        self.photo("glass")?;
        let glass = Arc::clone(&self.glass);
        let said = self.main(move |_| glass.message())?;
        if look.material != Material::Glass || said.is_some() {
            return Err("there should be glass, and nothing to say".into());
        }
        Ok(())
    }

    /// How long it takes from the order to open the window until its middle has
    /// another color on the screen.
    fn timing(&self) -> Result<(), Problem> {
        let Some(glimpse) = Glimpse::find() else {
            return self.note(&json!({ "not measured": "no quick copy of the screen" }));
        };
        self.put_behind("white")?;
        let place = self.place()?;
        let (x, y) = (
            place.origin.x + AROUND + 640.0,
            place.origin.y + AROUND + 60.0,
        );
        // The first round is the first window that this program ever shows. The ways
        // take turns, so that a busy moment of the machine meets all of them.
        for (material, ways) in [
            ("glass", &["all", "page not told", "only shown"][..]),
            ("solid", &["all", "only shown"][..]),
        ] {
            self.switch(material == "glass")?;
            let mut all = vec![Vec::new(); ways.len()];
            for round in 0..20 {
                for (way, times) in ways.iter().zip(&mut all) {
                    let before = glimpse.at(x, y).ok_or("the screen cannot be copied")?;
                    let start = Instant::now();
                    self.open_by(way)?;
                    let ordered = start.elapsed();
                    let (mut asked, mut changed) = (Duration::ZERO, None);
                    while start.elapsed() < Duration::from_secs(3) {
                        asked = start.elapsed();
                        if glimpse.at(x, y).is_some_and(|now| now != before) {
                            changed = Some(start.elapsed());
                            break;
                        }
                    }
                    let ms = |time: Duration| (time.as_secs_f64() * 10_000.0).round() / 10.0;
                    self.note(&json!({
                        "ground": material, "way": way, "round": round,
                        "order given ms": ms(ordered),
                        // The new color appeared between these two.
                        "copy begun ms": changed.map(|_| ms(asked)),
                        "seen ms": changed.map(ms),
                    }))?;
                    times.extend(changed.map(ms));
                    sleep(Duration::from_millis(500));
                    self.hide()?;
                    sleep(Duration::from_millis(500));
                }
            }
            for (way, mut times) in ways.iter().zip(all) {
                times.sort_by(f64::total_cmp);
                self.note(&json!({
                    "ground": material, "way": way, "windows": times.len(),
                    "median ms": times.get(times.len() / 2), "most ms": times.last(),
                }))?;
            }
        }
        Ok(())
    }

    /// Closes a window that never opened, as a panel or as Tauri makes it.
    fn close(&self, panel: bool) -> Result<(), Problem> {
        let address = WebviewUrl::App("strip.html".into());
        let made = WebviewWindowBuilder::new(&self.app, "closes", address)
            .decorations(false)
            .visible(false)
            .focused(false)
            .transparent(glass::can_draw())
            .build()?;
        page::wait_for(&made, "globalThis.presses === 0")?;
        let (glass, window) = (Arc::clone(&self.glass), made.clone());
        let observed = self.main(move |mtm| {
            let pointer = window.ns_window()?;
            let ready = panel.then(|| glass.prepare(WindowHandle::new(pointer)));
            let window = system::window(mtm, pointer as usize);
            Ok::<_, tauri::Error>(json!({
                "the panel": format!("{ready:?}"), "before it closes": system::observers(&window),
            }))
        })??;
        self.note(&observed)?;
        made.destroy()?;
        sleep(Duration::from_secs(2));
        self.main(|_| ())?;
        self.note(&json!({ "still running": true }))
    }

    /// "all" is what the product does. The other two leave something out, to show
    /// what the time goes into.
    fn open_by(&self, way: &str) -> Result<(), Problem> {
        let (glass, launcher, window) =
            (Arc::clone(&self.glass), self.launcher.clone(), self.handle);
        let [number, _] = self.windows;
        let (only, told) = (way == "only shown", way == "all");
        self.main(move |mtm| {
            let done = if only {
                let window = system::window(mtm, number);
                window.orderFrontRegardless();
                window.makeKeyWindow();
                Ok(())
            } else {
                let tell = |look| {
                    if told {
                        page::tell(&launcher, look, true);
                    }
                };
                glass.open(window, Self::now(Theme::Dark), tell).map(drop)
            };
            CATransaction::flush();
            done
        })??;
        Ok(())
    }

    /// The system changes while the launcher is open.
    fn system(&self) -> Result<(), Problem> {
        let heard = Arc::new(Mutex::new(Vec::<(Instant, Look)>::new()));
        let (glass, launcher, window) =
            (Arc::clone(&self.glass), self.launcher.clone(), self.handle);
        let ear = Arc::clone(&heard);
        // What the product does with the message: every open window changes.
        self.main(move |_| {
            MacAppearance.watch(Box::new(move |now| {
                ear.lock()
                    .expect("nobody panics")
                    .push((Instant::now(), now));
                let done = glass.change(window, now, |look| {
                    page::tell(&launcher, look, true);
                });
                println!("system: heard {now:?}, changed to {done:?}");
            }))
        })??;
        self.put_behind("bright")?;
        let now = MacAppearance.look()?;
        let main = self.main(|_| MacAppearance.look())??;
        self.note(&json!({ "asked on another thread": now, "asked on the main one": main }))?;
        self.open_window(now.theme)?;
        self.photo("0-start")?;

        let dark = now.theme == Theme::Dark;
        for (at, change) in [
            system::Change::Transparency(false),
            system::Change::Transparency(true),
            system::Change::Contrast(true),
            system::Change::Contrast(false),
            system::Change::Dark(!dark),
            system::Change::Dark(dark),
        ]
        .into_iter()
        .enumerate()
        {
            let name = format!("{}-{}", at + 1, change.name());
            let fits = |look: &Look| match change {
                system::Change::Transparency(on) => look.less_transparency != on,
                system::Change::Contrast(on) => look.more_contrast == on,
                system::Change::Dark(on) => (look.theme == Theme::Dark) == on,
            };
            let mut seen = json!(null);
            for way in change.ways() {
                heard.lock().expect("nobody panics").clear();
                let start = Instant::now();
                let done = way.go();
                let mut read = None;
                while read.is_none() && start.elapsed() < Duration::from_secs(8) {
                    sleep(Duration::from_millis(20));
                    let now = self.main(|_| MacAppearance.look())??;
                    read = fits(&now).then(|| start.elapsed().as_millis());
                }
                sleep(Duration::from_secs(1));
                let told = heard
                    .lock()
                    .expect("nobody panics")
                    .iter()
                    .find(|(_, look)| fits(look))
                    .map(|(at, _)| at.duration_since(start).as_millis());
                seen = json!({
                    "change": name, "way": way.name(), "done": done,
                    "read after ms": read, "told after ms": told,
                });
                self.note(&seen)?;
                if read.is_some() {
                    break;
                }
            }
            self.photo(&name)?;
            if seen["read after ms"].is_null() || seen["told after ms"].is_null() {
                // No message came. The next opening asks by itself.
                self.hide()?;
                let now = self.main(|_| MacAppearance.look())??;
                self.open_window(now.theme)?;
                self.photo(&format!("{name}-opened-again"))?;
            }
        }
        Ok(())
    }
}

type Given = sneck_contracts::capability::Answer<Look>;

/// The name of a theme, as it stands in the files.
fn word(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}
