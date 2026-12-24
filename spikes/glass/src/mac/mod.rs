mod ground;
mod page;
mod panel;
mod picture;
mod system;

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::ptr::NonNull;
use std::sync::mpsc;
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSModalPanelWindowLevel, NSScreen, NSWindow, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSOperationQueue};
use objc2_quartz_core::CATransaction;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::utils::config::Color;
use tauri::{ActivationPolicy, AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use ground::{Glass, Ground, Place, Style, Theme};
use picture::{AROUND, Glimpse, Numbers};

type Problem = Box<dyn std::error::Error + Send + Sync>;

/// The size of the launcher in points.
const WIDE: f64 = 832.0;
const HIGH: f64 = 512.0;

/// Long enough for the glass to get used to what is new behind it. The set
/// "settle" checks that.
const REST: Duration = Duration::from_millis(700);

/// Every set runs in a process of its own, so that one that fails does not take
/// the others with it.
const SETS: [&str; 7] = [
    "settle", "measure", "look", "pieces", "around", "panel", "timing",
];

const THEMES: [Theme; 2] = [Theme::Dark, Theme::Light];
const STAGES: [&str; 5] = ["bright", "dark", "white", "black", "text"];

pub fn main() -> ExitCode {
    let mut folder = std::env::temp_dir().join("sneck-glass");
    let mut set = None;
    let mut sharp = false;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match (argument.as_str(), &mut arguments) {
            ("--out", rest) => folder = rest.next().map_or(folder, PathBuf::from),
            ("--set", rest) => set = rest.next(),
            ("--sharp", _) => sharp = true,
            _ => {
                eprintln!("usage: sneck-glass [--out FOLDER] [--set NAME] [--sharp]");
                eprintln!("sets: {}, reduce", SETS.join(", "));
                return ExitCode::from(64);
            }
        }
    }
    if let Err(problem) = fs::create_dir_all(&folder) {
        eprintln!("{}: {problem}", folder.display());
        return ExitCode::FAILURE;
    }
    match set {
        Some(set) => run(set, folder, sharp),
        None => run_all(&folder, sharp),
    }
}

fn run_all(folder: &PathBuf, sharp: bool) -> ExitCode {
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
        if !done.is_ok_and(|done| done.success()) {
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
    if sharp {
        println!("{set}: two pixels per point: {:?}", system::sharpen());
    }
    let app = tauri::Builder::default()
        .setup(move |app| {
            if set == "panel" {
                app.set_activation_policy(ActivationPolicy::Accessory);
            }
            let desk = Desk::open(app.handle(), set, folder, start)?;
            let handle = app.handle().clone();
            thread::spawn(move || {
                let name = desk.set.clone();
                let done = desk.work();
                if let Err(problem) = &done {
                    eprintln!("{name}: {problem}");
                }
                handle.exit(i32::from(done.is_err()));
            });
            // Nobody waits for a window that hangs.
            let handle = app.handle().clone();
            thread::spawn(move || {
                sleep(Duration::from_secs(900));
                eprintln!("It took longer than 15 minutes");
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

/// Everything that a picture shows.
#[derive(Clone, Copy, PartialEq, Serialize)]
struct Shot {
    theme: Theme,
    stage: &'static str,
    /// The launcher has the keyboard.
    key: bool,
    glass: Ground,
    /// How much of the page's own ground lies between the glass and the text.
    cover: f64,
    words: bool,
    controls: &'static str,
    swatches: bool,
    row: &'static str,
    scroll: u32,
}

impl Shot {
    /// The material alone.
    const fn bare(theme: Theme, stage: &'static str, style: Style, tint: f64) -> Self {
        Self {
            theme,
            stage,
            key: true,
            glass: Some(Glass {
                style,
                tint,
                place: Place::Below,
            }),
            cover: 0.0,
            words: false,
            controls: "none",
            swatches: false,
            row: "solid",
            scroll: 0,
        }
    }

    /// The launcher on regular glass, with the cover that keeps every text
    /// readable whatever lies behind it.
    const fn launcher(theme: Theme, stage: &'static str) -> Self {
        Self {
            cover: match theme {
                Theme::Dark => 0.85,
                Theme::Light => 0.88,
            },
            words: true,
            controls: "fill",
            ..Self::bare(theme, stage, Style::Regular, 0.0)
        }
    }
}

/// What the window really was when the picture was taken.
#[derive(Serialize)]
struct Seen {
    key: bool,
    app_is_active: bool,
}

struct Desk {
    app: AppHandle,
    launcher: WebviewWindow,
    stage: WebviewWindow,
    /// The two windows as numbers, because a pointer may not leave its thread.
    windows: [usize; 2],
    set: String,
    folder: PathBuf,
    start: Instant,
}

/// The window behind one of those numbers.
fn window(_: MainThreadMarker, number: usize) -> Retained<NSWindow> {
    let pointer = NonNull::new(number as *mut NSWindow).expect("the window was made");
    // SAFETY: Tauri keeps both windows until the program ends, and the marker
    // shows that this is the main thread.
    unsafe { Retained::retain(pointer.as_ptr()) }.expect("the window is still there")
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
        let setup = page::setup(mtm);
        let address = "launcher.html?scene=search/usual";
        let launcher = WebviewWindowBuilder::new(app, "launcher", WebviewUrl::App(address.into()))
            .title("Sneck on glass")
            .decorations(false)
            .resizable(false)
            .visible(false)
            .position(
                ((screen.width - WIDE) / 2.0).round(),
                ((screen.height - HIGH) / 2.0).round(),
            )
            .inner_size(WIDE, HIGH)
            .transparent(setup.can_be_clear)
            .background_color(Color(0, 0, 0, 0))
            .with_webview_configuration(setup.configuration)
            .build()?;
        println!(
            "{set}: the page can be clear: {}, WebKit has the switch for materials: {}",
            setup.can_be_clear, setup.knows_materials,
        );
        let windows = [launcher.ns_window()? as usize, stage.ns_window()? as usize];
        // Both above the windows of other apps, which nobody wants in a picture.
        window(mtm, windows[1]).setLevel(NSModalPanelWindowLevel - 1);
        window(mtm, windows[0]).setLevel(NSModalPanelWindowLevel);
        ground::clear(&window(mtm, windows[0]));
        Ok(Self {
            app: app.clone(),
            launcher,
            stage,
            windows,
            set,
            folder,
            start,
        })
    }

    /// Runs something on the main thread, where the windows live.
    fn main<T: Send + 'static>(
        &self,
        work: impl FnOnce(MainThreadMarker, [usize; 2]) -> T + Send + 'static,
    ) -> Result<T, Problem> {
        let (sender, answer) = mpsc::channel();
        let windows = self.windows;
        self.app.run_on_main_thread(move || {
            let mtm = MainThreadMarker::new().expect("this is the main thread");
            let _ = sender.send(work(mtm, windows));
        })?;
        Ok(answer.recv_timeout(Duration::from_secs(20))?)
    }

    fn work(&self) -> Result<(), Problem> {
        page::wait_for(&self.stage, "typeof globalThis.stage === 'object'")?;
        page::wait_for(
            &self.launcher,
            "typeof globalThis.glass === 'object' && document.querySelector('.rows') !== null",
        )?;
        println!(
            "{}: both pages are ready after {:?}",
            self.set,
            self.start.elapsed()
        );
        page::order(&self.launcher, |order| {
            format!("glass.press(['ArrowDown', 'ArrowDown', 'ArrowDown'], {order})")
        })?;
        match self.set.as_str() {
            "settle" => self.settle(),
            "measure" => self.measure(),
            "look" => self.look(),
            "pieces" => self.pieces(),
            "around" => self.around(),
            "panel" => self.panel(),
            "timing" => self.timing(),
            "reduce" => self.reduce(),
            other => Err(format!("there is no set called {other}").into()),
        }
    }

    /// Adds a line to a file of the set.
    fn note(&self, file: &str, value: &Value) -> Result<(), Problem> {
        let path = self.folder.join(file);
        let mut file: File = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{value}")?;
        Ok(())
    }

    /// Puts something on the screen and waits until it rests.
    fn show(&self, shot: Shot) -> Result<Seen, Problem> {
        let Shot {
            theme,
            stage,
            key,
            glass,
            controls,
            ..
        } = shot;
        page::order(&self.stage, |order| {
            format!("stage.show('{stage}', {order})")
        })?;
        self.main(move |mtm, [launcher, stage]| {
            let launcher = window(mtm, launcher);
            ground::set(&launcher, theme, glass);
            ground::set_pieces(&launcher, controls == "native");
            launcher.orderFrontRegardless();
            if key {
                #[expect(deprecated, reason = "the newer one asks, and may be refused")]
                NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
                launcher.makeKeyWindow();
            } else {
                window(mtm, stage).makeKeyWindow();
            }
        })?;
        self.draw(shot)?;
        sleep(REST);
        self.seen()
    }

    fn draw(&self, shot: Shot) -> Result<(), Problem> {
        page::order(&self.launcher, |order| {
            let wish = json!({
                "order": order,
                "theme": shot.theme,
                "ground": if shot.glass.is_some() { "glass" } else { "solid" },
                "cover": shot.cover,
                "words": shot.words,
                "controls": shot.controls,
                "swatches": shot.swatches,
                "row": shot.row,
                "scroll": shot.scroll,
            });
            format!("glass.show({wish})")
        })
    }

    fn seen(&self) -> Result<Seen, Problem> {
        self.main(|mtm, [launcher, _]| Seen {
            key: window(mtm, launcher).isKeyWindow(),
            app_is_active: NSApplication::sharedApplication(mtm).isActive(),
        })
    }

    /// The launcher and a little around it, counted from the upper left corner
    /// of the screen.
    fn place(&self) -> Result<CGRect, Problem> {
        self.main(|mtm, [launcher, _]| {
            let CGRect { origin, size } = window(mtm, launcher).frame();
            // AppKit counts from the lower left corner of the first screen.
            let high = NSScreen::screens(mtm)
                .firstObject()
                .map_or(0.0, |s| s.frame().size.height);
            let top = high - origin.y - size.height;
            CGRect::new(
                CGPoint::new(origin.x - AROUND, top - AROUND),
                CGSize::new(size.width + 2.0 * AROUND, size.height + 2.0 * AROUND),
            )
        })
    }

    fn take(&self, name: &str) -> Result<Numbers, Problem> {
        let file = self.folder.join(format!("{}-{name}.png", self.set));
        picture::take(self.place()?, &file)?;
        picture::measure(&file)
    }

    fn photo(&self, name: &str, shot: Shot) -> Result<Numbers, Problem> {
        let seen = self.show(shot)?;
        let numbers = self.take(name)?;
        self.note(
            &format!("{}.jsonl", self.set),
            &json!({ "picture": name, "shows": shot, "really": seen, "numbers": numbers }),
        )?;
        if seen.key != shot.key {
            eprintln!(
                "{} {name}: the window should have key = {}",
                self.set, shot.key
            );
        }
        Ok(numbers)
    }

    /// How long the glass takes to get used to a new background, and what the
    /// system says.
    fn settle(&self) -> Result<(), Problem> {
        let mut facts = self.main(|mtm, _| system::describe(mtm))?;
        let effect = "glass.knows('-apple-system-glass-material')";
        facts["web pages take the glass effect"] = json!(page::ask(&self.launcher, effect)?);
        facts["glass is allowed"] = json!(ground::is_allowed());
        facts["graphics at rest"] = json!(system::graphics_load());
        for theme in THEMES {
            for (from, to) in [("black", "white"), ("white", "black")] {
                let shot = Shot::bare(theme, from, Style::Regular, 0.0);
                self.show(shot)?;
                sleep(Duration::from_secs(2));
                page::order(&self.stage, |order| format!("stage.show('{to}', {order})"))?;
                let start = Instant::now();
                for wait in [0, 150, 300, 700, 1500, 3000] {
                    sleep(Duration::from_millis(wait).saturating_sub(start.elapsed()));
                    let after = start.elapsed().as_millis();
                    let numbers = self.take("moment")?;
                    self.note(
                        "settle.jsonl",
                        &json!({
                            "theme": theme, "from": from, "to": to,
                            "asked after ms": after, "taken by ms": start.elapsed().as_millis(),
                            "middle": numbers.middle,
                        }),
                    )?;
                }
            }
        }
        facts["graphics after changes"] = json!(system::graphics_load());
        fs::remove_file(self.folder.join("settle-moment.png"))?;
        println!("{facts:#}");
        self.note("system.json", &facts)
    }

    /// The material alone, over plain colors, edges and text.
    fn measure(&self) -> Result<(), Problem> {
        for theme in THEMES {
            for key in [true, false] {
                for style in [Style::Regular, Style::Clear] {
                    for tint in [0.0, 0.25, 0.5, 0.7, 0.85] {
                        for stage in ["white", "black", "gray", "edge", "text", "bright", "dark"] {
                            let shot = Shot {
                                key,
                                ..Shot::bare(theme, stage, style, tint)
                            };
                            let name = format!(
                                "{}-{}-{}-tint{:02}-{stage}",
                                word(theme),
                                if key { "key" } else { "notkey" },
                                word(style),
                                (tint * 100.0) as u32,
                            );
                            self.photo(&name, shot)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The interface, on glass and on the solid ground.
    fn look(&self) -> Result<(), Problem> {
        for theme in THEMES {
            for stage in STAGES {
                for key in [true, false] {
                    let name = |kind: &str| {
                        let key = if key { "key" } else { "notkey" };
                        format!("{}-{kind}-{stage}-{key}", word(theme))
                    };
                    let usual = Shot {
                        key,
                        ..Shot::launcher(theme, stage)
                    };
                    self.photo(&name("glass"), usual)?;
                    let thinner = Shot {
                        cover: 0.6,
                        row: "soft",
                        scroll: 60,
                        ..usual
                    };
                    self.photo(&name("thinner"), thinner)?;
                    self.photo(
                        &name("solid"),
                        Shot {
                            glass: None,
                            ..usual
                        },
                    )?;
                }
            }
        }
        Ok(())
    }

    /// The ways to draw the two controls at the bottom.
    fn pieces(&self) -> Result<(), Problem> {
        for theme in THEMES {
            for stage in ["bright", "white", "black"] {
                for controls in ["fill", "page-glass", "page-blur", "native"] {
                    let shot = Shot {
                        controls,
                        scroll: 60,
                        ..Shot::launcher(theme, stage)
                    };
                    self.photo(&format!("{}-{stage}-{controls}", word(theme)), shot)?;
                }
                // What WebKit draws for each effect, on the glass and without it.
                let shot = Shot {
                    controls: "none",
                    swatches: true,
                    scroll: 60,
                    ..Shot::launcher(theme, stage)
                };
                self.photo(&format!("{}-{stage}-effects", word(theme)), shot)?;
                let solid = Shot {
                    glass: None,
                    ..shot
                };
                self.photo(&format!("{}-{stage}-effects-solid", word(theme)), solid)?;
            }
        }
        Ok(())
    }

    /// The web view inside the glass, which is what Apple advises.
    fn around(&self) -> Result<(), Problem> {
        let place = Place::Around;
        for theme in THEMES {
            for stage in ["white", "black", "bright", "text"] {
                let shot = Shot::launcher(theme, stage);
                let glass = shot.glass.map(|glass| Glass { place, ..glass });
                self.photo(&format!("{}-{stage}", word(theme)), Shot { glass, ..shot })?;
                let bare = Shot {
                    glass,
                    ..Shot::bare(theme, stage, Style::Regular, 0.0)
                };
                self.photo(&format!("{}-{stage}-bare", word(theme)), bare)?;
            }
        }
        // Whether the page still draws and still hears the keyboard.
        page::order(&self.launcher, |order| {
            format!("glass.type('weather Lisbon', {order})")
        })?;
        let shot = Shot::launcher(Theme::Dark, "bright");
        let glass = shot.glass.map(|glass| Glass { place, ..glass });
        self.photo("dark-bright-typed", Shot { glass, ..shot })?;
        Ok(())
    }

    /// A panel that has the keyboard while another app is in front.
    fn panel(&self) -> Result<(), Problem> {
        let converted =
            self.main(|mtm, [launcher, _]| panel::convert(mtm, &window(mtm, launcher)))?;
        println!("panel: {converted}");
        self.note("panel.jsonl", &converted)?;
        for theme in THEMES {
            for stage in ["white", "black", "bright", "dark"] {
                for key in [true, false] {
                    for words in [false, true] {
                        let shot = if words {
                            Shot::launcher(theme, stage)
                        } else {
                            Shot::bare(theme, stage, Style::Regular, 0.0)
                        };
                        let name = format!(
                            "{}-{stage}-{}{}",
                            word(theme),
                            if key { "key" } else { "notkey" },
                            if words { "" } else { "-bare" },
                        );
                        self.photo_of_panel(&name, Shot { key, ..shot })?;
                    }
                }
            }
        }
        Ok(())
    }

    fn photo_of_panel(&self, name: &str, shot: Shot) -> Result<(), Problem> {
        let Shot {
            theme,
            stage,
            key,
            glass,
            ..
        } = shot;
        page::order(&self.stage, |order| {
            format!("stage.show('{stage}', {order})")
        })?;
        Command::new("/usr/bin/open")
            .args(["-a", "Finder"])
            .status()?;
        sleep(Duration::from_millis(300));
        self.main(move |mtm, [launcher, _]| {
            let panel = window(mtm, launcher);
            panel.orderOut(None);
            ground::set(&panel, theme, glass);
            panel.orderFrontRegardless();
            if key {
                panel.makeKeyWindow();
            }
        })?;
        self.draw(shot)?;
        sleep(REST);
        let seen = self.seen()?;
        let front = self.main(|mtm, [launcher, _]| {
            let front = NSWorkspace::sharedWorkspace().frontmostApplication();
            (
                front
                    .and_then(|app| app.bundleIdentifier())
                    .map(|name| name.to_string()),
                panel::class_of(&window(mtm, launcher)),
            )
        })?;
        let numbers = self.take(name)?;
        self.note(
            "panel.jsonl",
            &json!({
                "picture": name, "shows": shot, "really": seen,
                "app in front": front.0, "class": front.1, "numbers": numbers,
            }),
        )
    }

    /// How long it takes from the order to show the window until its middle has
    /// another color on the screen.
    fn timing(&self) -> Result<(), Problem> {
        let Some(glimpse) = Glimpse::find() else {
            return self.note(
                "timing.jsonl",
                &json!({ "not measured": "no quick copy of the screen" }),
            );
        };
        page::order(&self.stage, |order| format!("stage.show('white', {order})"))?;
        let place = self.place()?;
        let (x, y) = (
            place.origin.x + AROUND + 640.0,
            place.origin.y + AROUND + 60.0,
        );
        let glass = Shot::launcher(Theme::Dark, "white");
        // The first round is the first glass that this program ever shows.
        for (kind, shot) in [
            ("glass", glass),
            (
                "solid",
                Shot {
                    glass: None,
                    ..glass
                },
            ),
        ] {
            for round in 0..12 {
                let started = Instant::now();
                self.main(move |mtm, [launcher, _]| {
                    let launcher = window(mtm, launcher);
                    launcher.orderOut(None);
                    if round == 0 {
                        ground::set(&launcher, shot.theme, shot.glass);
                    }
                })?;
                let made = started.elapsed();
                self.draw(shot)?;
                sleep(Duration::from_millis(500));
                let before = glimpse.at(x, y).ok_or("the screen cannot be copied")?;
                let start = Instant::now();
                self.main(|mtm, [launcher, _]| {
                    window(mtm, launcher).makeKeyAndOrderFront(None);
                    CATransaction::flush();
                })?;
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
                self.note(
                    "timing.jsonl",
                    &json!({
                        "ground": kind, "round": round,
                        "changing the ground ms": (round == 0).then(|| ms(made)),
                        "order given ms": ms(ordered),
                        // The new color appeared between these two.
                        "copy begun ms": changed.map(|_| ms(asked)),
                        "seen ms": changed.map(ms),
                    }),
                )?;
                sleep(Duration::from_millis(300));
            }
        }
        Ok(())
    }

    /// Waits for "Reduce transparency", which somebody else switches on, and
    /// shows what the system makes of its glass then.
    fn reduce(&self) -> Result<(), Problem> {
        let (sender, heard) = mpsc::channel();
        self.main(move |_, _| {
            let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| {
                let _ = sender.send(Instant::now());
            });
            let center = NSWorkspace::sharedWorkspace().notificationCenter();
            // SAFETY: A constant of AppKit, and the main queue runs the block on
            // the main thread.
            let token = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
            };
            // It has to listen until the program ends.
            std::mem::forget(token);
        })?;
        let reduced = |desk: &Self| {
            desk.main(|_, _| {
                NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
            })
        };
        println!(
            "reduce: it is {} at the start",
            if reduced(self)? { "on" } else { "off" }
        );
        self.photo(
            "before",
            Shot::bare(Theme::Dark, "bright", Style::Regular, 0.0),
        )?;
        let start = Instant::now();
        while !reduced(self)? && start.elapsed() < Duration::from_secs(40) {
            sleep(Duration::from_millis(200));
        }
        let facts = json!({
            "reduce transparency": reduced(self)?,
            "seen after ms": start.elapsed().as_millis(),
            "the system told us": heard.try_recv().is_ok(),
            "glass is allowed": ground::is_allowed(),
        });
        println!("reduce: {facts}");
        self.note("reduce.jsonl", &facts)?;
        for theme in THEMES {
            for stage in STAGES {
                for style in [Style::Regular, Style::Clear] {
                    let shot = Shot::bare(theme, stage, style, 0.0);
                    self.photo(&format!("{}-{}-{stage}", word(theme), word(style)), shot)?;
                }
            }
            let shot = Shot {
                glass: None,
                ..Shot::launcher(theme, "bright")
            };
            self.photo(&format!("{}-solid-bright", word(theme)), shot)?;
        }
        Ok(())
    }
}

/// The name of a theme or a style, as it stands in the files.
fn word(value: impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}
