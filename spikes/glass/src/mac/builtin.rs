//! Photographs what macOS itself shows, opened with real keys and clicks. The
//! pictures are only for measuring and never go into the repository.

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, ExitCode};
use std::thread::sleep;
use std::time::Duration;

use objc2_app_kit::NSNormalWindowLevel;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use serde_json::{Value, json};
use sneck_contracts::capability::Theme;

use super::access::{self, Part};
use super::room::{self, Room};
use super::{Problem, input, word};

const AROUND: f64 = 40.0;

pub fn main(folder: PathBuf, theme: Theme) -> ExitCode {
    room::enter(folder, 14, NSNormalWindowLevel - 1, move |room| {
        let photographer = Photographer { room, theme };
        photographer.work()
    })
}

struct Photographer<'a> {
    room: &'a Room,
    theme: Theme,
}

type Step<'a> = (&'a str, fn(&Photographer<'a>) -> Result<(), Problem>);

impl<'a> Photographer<'a> {
    fn work(&self) -> Result<(), Problem> {
        let turned = room::turn(self.theme);
        self.room.put_behind("bright")?;
        self.room.park();
        self.note(&json!({
            "theme": word(self.theme),
            "turned": turned,
            "may read other apps": access::is_allowed(),
            "may press keys": input::is_allowed(),
        }))?;
        self.whole("start")?;
        let steps: [Step; 6] = [
            ("Spotlight", Self::spotlight),
            ("alert", Self::alert),
            ("Finder", Self::finder),
            ("menus", Self::menus),
            ("System Settings", Self::settings),
            ("Spotlight again", Self::categories),
        ];
        for (name, step) in steps {
            println!("{}: {name}", word(self.theme));
            // One thing that does not open must not cost the others.
            if let Err(problem) = step(self) {
                eprintln!("{name}: {problem}");
                self.note(&json!({ "failed": name, "why": problem.to_string() }))?;
                self.whole(&format!("failed-{}", name.replace(' ', "-")))?;
                input::chord("Esc");
                input::chord("Esc");
            }
        }
        Ok(())
    }

    fn note(&self, value: &Value) -> Result<(), Problem> {
        room::note(
            &self
                .room
                .folder
                .join(format!("notes-{}.jsonl", word(self.theme))),
            value,
        )
    }

    /// Everything on the screen.
    fn whole(&self, name: &str) -> Result<(), Problem> {
        self.photo(name, None, None)
    }

    /// A picture, the windows on the screen at that moment, and every part of an app.
    fn photo(&self, name: &str, place: Option<CGRect>, app: Option<i32>) -> Result<(), Problem> {
        let name = format!("{name}-{}", word(self.theme));
        let place = place.map(|CGRect { origin, size }| {
            let (left, top) = ((origin.x - AROUND).max(0.0), (origin.y - AROUND).max(0.0));
            CGRect::new(
                CGPoint::new(left.floor(), top.floor()),
                CGSize::new(
                    origin.x + size.width + AROUND - left.floor(),
                    origin.y + size.height + AROUND - top.floor(),
                ),
            )
        });
        self.room
            .photo(place, &self.room.folder.join(format!("{name}.png")))?;
        let facts = json!({
            "picture": name,
            "upper left corner": place.map_or([0.0, 0.0], |place| [place.origin.x, place.origin.y]),
            "windows": access::windows(),
            "parts": app.map(|process| Part::app(process).tree()),
        });
        fs::write(
            self.room.folder.join(format!("{name}.json")),
            format!("{facts:#}"),
        )?;
        println!("  {name}");
        Ok(())
    }

    fn spotlight(&self) -> Result<(), Problem> {
        input::chord("Cmd+Space");
        sleep(Duration::from_secs(2));
        if spotlight_window().is_none() {
            println!("  Command and Space did not open Spotlight");
            self.whole("spotlight-by-key")?;
            open(&["/System/Library/CoreServices/Spotlight.app"])?;
            sleep(Duration::from_secs(3));
        }
        let (process, _) = spotlight_window().ok_or("Spotlight has no window")?;
        // macOS may explain it the first time.
        if let Some(button) = Part::app(process).find(&|part| part.is_called("Continue")) {
            self.whole("spotlight-first")?;
            button.act("AXPress");
            sleep(Duration::from_secs(2));
        }
        self.spot("spotlight-open")?;
        input::write("cal");
        sleep(Duration::from_secs(4));
        self.spot("spotlight-typed")?;
        input::chord("Down");
        self.spot("spotlight-selected-2")?;
        input::chord("Down");
        input::chord("Down");
        self.spot("spotlight-selected-4")?;
        input::chord("Cmd+A");
        input::write("system");
        sleep(Duration::from_secs(4));
        self.spot("spotlight-typed-system")?;
        input::chord("Cmd+A");
        input::write("12*14");
        sleep(Duration::from_secs(3));
        self.spot("spotlight-typed-sum")?;
        input::chord("Cmd+A");
        input::chord("Backspace");
        sleep(Duration::from_secs(1));
        input::chord("Esc");
        input::chord("Esc");
        sleep(Duration::from_secs(1));
        Ok(())
    }

    fn spot(&self, name: &str) -> Result<(), Problem> {
        let (process, place) = spotlight_window().ok_or("Spotlight has closed")?;
        self.photo(name, Some(place), Some(process))
    }

    /// The categories of Spotlight, which come with the pointer and with the keys
    /// Command and 1 to 4.
    fn categories(&self) -> Result<(), Problem> {
        input::chord("Cmd+Space");
        sleep(Duration::from_secs(2));
        if spotlight_window().is_none() {
            open(&["/System/Library/CoreServices/Spotlight.app"])?;
            sleep(Duration::from_secs(3));
        }
        let (process, place) = spotlight_window().ok_or("Spotlight has no window")?;
        let field = Part::app(process)
            .find(&|part| part.text("AXRole").as_deref() == Some("AXTextField"))
            .and_then(|field| field.place())
            .unwrap_or(place);
        input::point(CGPoint::new(
            field.origin.x + field.size.width / 2.0,
            field.origin.y + field.size.height / 2.0,
        ));
        sleep(Duration::from_secs(1));
        self.spot("spotlight-pointer")?;
        self.room.park();
        for number in 1..=4 {
            input::chord(&format!("Cmd+{number}"));
            sleep(Duration::from_secs(2));
            self.spot(&format!("spotlight-category-{number}"))?;
        }
        input::chord("Esc");
        input::chord("Esc");
        input::chord("Esc");
        sleep(Duration::from_secs(1));
        Ok(())
    }

    fn alert(&self) -> Result<(), Problem> {
        let mut child = Alert(
            Command::new(std::env::current_exe()?)
                .args(["--alert", word(self.theme)])
                .spawn()?,
        );
        sleep(Duration::from_secs(3));
        let process = child.0.id() as i32;
        let place = window_of(process).ok_or("the alert has no window")?;
        self.photo("alert", Some(place), Some(process))?;
        let _ = child.0.kill();
        Ok(())
    }

    /// A folder with a few files, shown as a list.
    fn finder(&self) -> Result<(), Problem> {
        let home = PathBuf::from(std::env::var_os("HOME").ok_or("there is no home")?);
        let folder = home.join("Documents/Plans");
        for inner in ["Letters", "Pictures", "Receipts", "Travel"] {
            fs::create_dir_all(folder.join(inner))?;
        }
        for file in [
            "Budget.txt",
            "Calendar notes.txt",
            "Garden.txt",
            "Menu for Friday.txt",
            "Packing list.txt",
            "Timetable.csv",
        ] {
            fs::write(folder.join(file), "Nothing of importance.\n")?;
        }
        let place = "{260, 120, 1120, 640}";
        script(&format!(
            r#"tell application "Finder"
                activate
                close every window
                set shown to make new Finder window to (POSIX file "{}" as alias)
                set current view of shown to list view
                set sidebar width of shown to 180
                set bounds of shown to {place}
            end tell"#,
            folder.display()
        ))?;
        sleep(Duration::from_secs(3));
        let process = number_of("Finder").ok_or("Finder does not run")?;
        self.photo("finder-list", window_of(process), Some(process))?;
        let app = Part::app(process);
        let row = |name: &str| {
            let name = name.to_owned();
            app.find(&move |part| {
                matches!(
                    part.text("AXRole").as_deref(),
                    Some("AXTextField" | "AXStaticText")
                ) && part.is_called(&name)
            })
            .and_then(|part| part.place())
            .map(middle)
        };
        // Accessibility may hide the end of a file's name.
        let garden = row("Garden.txt").or_else(|| row("Garden"));
        if let Some(garden) = garden {
            input::click(garden);
            self.photo("finder-selected", window_of(process), Some(process))?;
            input::click_right(garden);
            sleep(Duration::from_secs(1));
            self.whole("finder-context")?;
            input::chord("Down");
            input::chord("Down");
            self.photo("finder-context-selected", None, Some(process))?;
            input::chord("Esc");
        } else {
            self.note(&json!({ "missing": "the row Garden.txt in Finder" }))?;
        }
        input::chord("Cmd+F");
        sleep(Duration::from_secs(1));
        self.photo("finder-search", window_of(process), None)?;
        input::write("time");
        sleep(Duration::from_secs(3));
        self.photo("finder-search-typed", window_of(process), Some(process))?;
        input::chord("Esc");
        input::chord("Esc");
        Ok(())
    }

    /// Menus of the menu bar, while Finder is in front.
    fn menus(&self) -> Result<(), Problem> {
        script(r#"tell application "Finder" to activate"#)?;
        sleep(Duration::from_secs(1));
        let process = number_of("Finder").ok_or("Finder does not run")?;
        let bar = Part::app(process)
            .find(&|part| part.text("AXRole").as_deref() == Some("AXMenuBar"))
            .ok_or("Finder shows no menu bar")?;
        for name in ["File", "Edit", "View", "Apple"] {
            let Some(place) = bar
                .parts("AXChildren")
                .iter()
                .find(|part| part.is_called(name))
                .and_then(Part::place)
            else {
                self.note(&json!({ "missing": format!("the menu {name}") }))?;
                continue;
            };
            input::click(middle(place));
            sleep(Duration::from_secs(1));
            self.whole(&format!("menu-{name}"))?;
            if name == "File" {
                input::chord("Down");
                input::chord("Down");
                self.photo("menu-File-selected", None, Some(process))?;
            }
            input::chord("Esc");
            input::chord("Esc");
            sleep(Duration::from_millis(500));
        }
        script(r#"tell application "Finder" to close every window"#)?;
        Ok(())
    }

    fn settings(&self) -> Result<(), Problem> {
        let panes = [
            ("general", "com.apple.systempreferences.GeneralSettings"),
            ("appearance", "com.apple.Appearance-Settings.extension"),
            ("spotlight", "com.apple.Spotlight-Settings.extension"),
            ("keyboard", "com.apple.Keyboard-Settings.extension"),
        ];
        for (name, pane) in panes {
            open(&[&format!("x-apple.systempreferences:{pane}")])?;
            sleep(Duration::from_secs(5));
            let process = number_of("System Settings").ok_or("System Settings has no window")?;
            self.photo(
                &format!("settings-{name}"),
                window_of(process),
                Some(process),
            )?;
        }
        let process = number_of("System Settings").ok_or("System Settings has no window")?;
        if let Some(field) = Part::app(process)
            .find(&|part| part.text("AXSubrole").as_deref() == Some("AXSearchField"))
            .and_then(|field| field.place())
        {
            input::click(middle(field));
            input::write("key");
            sleep(Duration::from_secs(3));
            self.photo("settings-search", window_of(process), Some(process))?;
        }
        let _ = Command::new("/usr/bin/killall")
            .arg("System Settings")
            .status();
        sleep(Duration::from_secs(1));
        Ok(())
    }
}

/// An alert that goes away with whoever holds it.
struct Alert(Child);

impl Drop for Alert {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn middle(CGRect { origin, size }: CGRect) -> CGPoint {
    CGPoint::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0)
}

fn open(what: &[&str]) -> Result<(), Problem> {
    let done = Command::new("/usr/bin/open").args(what).status()?;
    if done.success() {
        Ok(())
    } else {
        Err(format!("open {what:?}: {done}").into())
    }
}

fn script(words: &str) -> Result<String, Problem> {
    let done = Command::new("/usr/bin/osascript")
        .args(["-e", words])
        .output()?;
    if done.status.success() {
        Ok(String::from_utf8_lossy(&done.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&done.stderr)
            .trim()
            .to_owned()
            .into())
    }
}

/// The windows of an app that are large enough to count, from the front to the back.
fn found(fits: impl Fn(&Value) -> bool) -> Vec<(i32, CGRect)> {
    let windows = access::windows();
    windows
        .as_array()
        .into_iter()
        .flatten()
        .filter(|window| fits(window))
        .filter_map(|window| {
            let part = |at: usize| window["place"][at].as_f64();
            let place = CGRect::new(
                CGPoint::new(part(0)?, part(1)?),
                CGSize::new(part(2)?, part(3)?),
            );
            (place.size.width > 100.0 && place.size.height > 40.0)
                .then_some((window["process"].as_f64()? as i32, place))
        })
        .collect()
}

fn spotlight_window() -> Option<(i32, CGRect)> {
    found(|window| window["app"] == "Spotlight" && window["alpha"].as_f64() > Some(0.0))
        .into_iter()
        .next()
}

/// The first ordinary window of a process. Alerts float over the others.
fn window_of(process: i32) -> Option<CGRect> {
    found(|window| {
        window["process"].as_f64() == Some(f64::from(process))
            && window["layer"]
                .as_f64()
                .is_some_and(|layer| (0.0..20.0).contains(&layer))
    })
    .into_iter()
    .map(|(_, place)| place)
    .next()
}

fn number_of(app: &str) -> Option<i32> {
    let done = Command::new("/usr/bin/pgrep")
        .args(["-x", app])
        .output()
        .ok()?;
    String::from_utf8_lossy(&done.stdout)
        .lines()
        .next()
        .and_then(|line| line.trim().parse().ok())
}
