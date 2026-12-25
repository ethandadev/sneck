//! Photographs built pages on the real glass. Every design is a folder with a file
//! `shots.json`, which the README describes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use objc2::runtime::AnyClass;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSAppearanceCustomization, NSApplication, NSGlassEffectView, NSNormalWindowLevel, NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSObjectProtocol;
use serde_json::{Value, json};
use sneck_contracts::capability::{Appearance, Look, Material, Theme};
use sneck_platform::glass::{Glass, WindowHandle};
use sneck_platform::macos::MacAppearance;

use super::room::{self, Room};
use super::view::{self, Page};
use super::{Problem, input, system, word};

/// How much of the surroundings a picture shows, in points.
const AROUND: f64 = 48.0;
const REST: Duration = Duration::from_millis(700);

/// Photographs every design in a folder, each in a process of its own.
pub fn all(designs: &Path, folder: &Path) -> ExitCode {
    let mut found: Vec<PathBuf> = fs::read_dir(designs)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("shots.json").is_file())
        .collect();
    found.sort();
    let mut failed = Vec::new();
    for design in &found {
        let name = design.file_name().unwrap_or_default();
        println!("== {}", name.display());
        let done = std::env::current_exe().and_then(|program| {
            Command::new(program)
                .arg("--design")
                .arg(design)
                .arg("--out")
                .arg(folder.join(name))
                .status()
        });
        if !done.is_ok_and(|done| done.success()) {
            failed.push(name.display().to_string());
        }
    }
    println!("{} designs, failed: {failed:?}", found.len());
    if found.is_empty() || !failed.is_empty() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Photographs one design.
pub fn one(design: &Path, folder: PathBuf) -> ExitCode {
    let plan = fs::read(design.join("shots.json"))
        .map_err(Problem::from)
        .and_then(|bytes| Ok(serde_json::from_slice::<Value>(&bytes)?));
    let plan = match plan {
        Ok(plan) => plan,
        Err(problem) => {
            eprintln!("{}: {problem}", design.join("shots.json").display());
            return ExitCode::FAILURE;
        }
    };
    let design = design.to_path_buf();
    room::enter(folder, 25, NSNormalWindowLevel - 1, move |room| {
        let camera = Camera::new(room);
        let mut failed = Vec::new();
        for shot in plan["shots"].as_array().into_iter().flatten() {
            let shot = Shot::read(&design, &plan, shot);
            if let Err(problem) = camera.take(&shot) {
                eprintln!("{}: {problem}", shot.name);
                room::note(
                    &room.folder.join("notes.jsonl"),
                    &json!({ "shot": shot.name, "failed": problem.to_string() }),
                )?;
                failed.push(shot.name);
            }
        }
        room.main(view::close)?;
        if failed.is_empty() {
            Ok(())
        } else {
            Err(format!("these shots failed: {}", failed.join(", ")).into())
        }
    })
}

/// One state of one page. What a shot does not say, it takes from the whole file.
struct Shot {
    name: String,
    page: Page,
    radius: f64,
    /// Whether the window lies on glass.
    glass: bool,
    themes: Vec<Theme>,
    over: Vec<String>,
    steps: Vec<Value>,
}

impl Shot {
    fn read(design: &Path, plan: &Value, shot: &Value) -> Self {
        let get = |key: &str| {
            let own = &shot[key];
            if own.is_null() { &plan[key] } else { own }
        };
        let number = |key: &str, usual: f64| get(key).as_f64().unwrap_or(usual);
        let file = |key: &str| get(key).as_str().map(|name| design.join(name));
        let words = |key: &str, usual: &[&str]| -> Vec<String> {
            get(key).as_array().map_or_else(
                || usual.iter().map(|word| (*word).to_owned()).collect(),
                |list| {
                    list.iter()
                        .filter_map(|word| word.as_str().map(str::to_owned))
                        .collect()
                },
            )
        };
        let framed = get("framed").as_bool().unwrap_or(false);
        Self {
            name: shot["name"].as_str().unwrap_or("unnamed").to_owned(),
            page: Page {
                pages: file("pages").unwrap_or_else(|| design.to_path_buf()),
                style: file("style"),
                script: file("script"),
                address: get("page").as_str().unwrap_or("index.html").to_owned(),
                size: CGSize::new(number("width", 832.0), number("height", 528.0)),
                framed,
            },
            radius: number("radius", 28.0),
            glass: !framed && get("glass").as_bool().unwrap_or(true),
            themes: words("themes", &["dark", "light"])
                .iter()
                .map(|theme| match theme.as_str() {
                    "light" => Theme::Light,
                    _ => Theme::Dark,
                })
                .collect(),
            over: words("over", &["bright", "dark", "white"]),
            steps: get("do").as_array().cloned().unwrap_or_default(),
        }
    }
}

struct Camera<'a> {
    room: &'a Room,
    glass: Arc<Glass>,
}

impl<'a> Camera<'a> {
    fn new(room: &'a Room) -> Self {
        // The note about the first drawing of glass belongs to this process alone.
        let data = std::env::temp_dir().join(format!("sneck-camera-{}", std::process::id()));
        let _ = fs::create_dir_all(&data);
        Self {
            room,
            glass: Arc::new(Glass::start(&data, true)),
        }
    }

    fn take(&self, shot: &Shot) -> Result<(), Problem> {
        let room = self.room;
        let (Some(first), Some(ground)) = (shot.themes.first(), shot.over.first()) else {
            return Err("a shot needs a theme and something behind it".into());
        };
        room.put_behind(ground)?;
        let page = shot.page.clone();
        let window = room.main(move |mtm| view::open(mtm, &page))??;
        self.show(shot, window, *first, true)?;
        let state = view::settle(room)?;
        println!("{}: {state}", shot.name);
        room.park();
        for step in &shot.steps {
            self.step(step)?;
        }
        for theme in &shot.themes {
            self.show(shot, window, *theme, false)?;
            for over in &shot.over {
                room.put_behind(over)?;
                sleep(REST);
                let state = view::settle(room)?;
                let name = format!("{}-{}-{over}", shot.name, word(*theme));
                room.photo(
                    Some(self.place()?),
                    &room.folder.join(format!("{name}.png")),
                )?;
                let typed = view::ask(
                    room,
                    "document.activeElement?.value ?? document.activeElement?.className ?? null",
                )?;
                let facts =
                    room.main(|mtm| view::with(mtm, |window, _| system::facts(mtm, window)))?;
                room::note(
                    &room.folder.join("notes.jsonl"),
                    &json!({ "picture": name, "page": state, "focus": typed, "window": facts }),
                )?;
            }
        }
        room.main(view::close)?;
        Ok(())
    }

    /// Shows the window, or changes what an open one looks like.
    fn show(
        &self,
        shot: &Shot,
        window: WindowHandle,
        theme: Theme,
        first: bool,
    ) -> Result<(), Problem> {
        let glass = Arc::clone(&self.glass);
        let (radius, on_glass, framed) = (shot.radius, shot.glass, shot.page.framed);
        self.room.main(move |mtm| {
            dress(
                mtm,
                &glass,
                window,
                theme,
                first,
                (on_glass, framed, radius),
            )
        })??;
        sleep(REST);
        Ok(())
    }

    /// The window and a little around it, from the upper left corner of the screen.
    fn place(&self) -> Result<CGRect, Problem> {
        let place = self
            .room
            .main(|mtm| view::with(mtm, |window, _| system::place(mtm, window)))?;
        let CGRect { origin, size } = place.ok_or("no window is open")?;
        let more = AROUND - super::picture::AROUND;
        Ok(CGRect::new(
            CGPoint::new(origin.x - more, origin.y - more),
            CGSize::new(size.width + 2.0 * more, size.height + 2.0 * more),
        ))
    }

    /// Where the middle of something on the page is on the screen.
    fn find(&self, selector: &str) -> Result<CGPoint, Problem> {
        let answer = view::ask(self.room, &format!("camera.find({})", json!(selector)))?;
        let (Some(x), Some(y)) = (answer[0].as_f64(), answer[1].as_f64()) else {
            return Err(format!("there is no {selector} on the page").into());
        };
        let around = super::picture::AROUND;
        let [left, top] = self
            .room
            .main(|mtm| {
                view::with(mtm, |window, _| {
                    let outside = system::place(mtm, window);
                    // The page begins below the title bar.
                    let inside = window.contentLayoutRect().size.height;
                    let bar = window.frame().size.height - inside;
                    [outside.origin.x, outside.origin.y + bar]
                })
            })?
            .ok_or("no window is open")?;
        Ok(CGPoint::new(left + around + x, top + around + y))
    }

    fn step(&self, step: &Value) -> Result<(), Problem> {
        println!("  {step}");
        if let Some(words) = step["type"].as_str() {
            input::write(words);
        } else if let Some(keys) = step["press"].as_str() {
            if !input::chord(keys) {
                return Err(format!("nobody knows the key {keys}").into());
            }
        } else if let Some(selector) = step["click"].as_str() {
            input::click(self.find(selector)?);
        } else if let Some(selector) = step["point"].as_str() {
            input::point(self.find(selector)?);
        } else if let Some(selector) = step["scroll"].as_str() {
            input::point(self.find(selector)?);
            input::scroll(-step["by"].as_i64().unwrap_or(300) as i32);
        } else if let Some(script) = step["script"].as_str() {
            view::work(self.room, script)?;
        } else if let Some(ms) = step["wait"].as_u64() {
            sleep(Duration::from_millis(ms));
        } else {
            return Err(format!("nobody knows the step {step}").into());
        }
        view::settle(self.room)?;
        Ok(())
    }
}

fn dress(
    mtm: MainThreadMarker,
    glass: &Glass,
    handle: WindowHandle,
    theme: Theme,
    first: bool,
    (on_glass, framed, radius): (bool, bool, f64),
) -> Result<(), Problem> {
    let now = Look {
        theme,
        material: Material::Solid,
        ..MacAppearance.look()?
    };
    let tell = |look: Look| {
        let script = format!("globalThis.camera?.show({})", json!(look));
        let told = view::with(mtm, |_, page| page.evaluate_script(&script));
        if !matches!(told, Some(Ok(()))) {
            eprintln!("the page was not told: {told:?}");
        }
    };
    if framed {
        view::with(mtm, |window, page| {
            window.setAppearance(system::appearance(theme).as_deref());
            if first {
                window.makeKeyAndOrderFront(None);
                let _ = page.focus();
                #[expect(deprecated, reason = "the newer one asks, and may be refused")]
                NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
            }
        });
        tell(now);
        return Ok(());
    }
    glass.switch(on_glass);
    if first {
        glass.prepare(handle)?;
        glass.open(handle, now, tell)?;
    } else {
        glass.change(handle, now, tell)?;
    }
    view::with(mtm, |window, page| {
        if first && let Err(problem) = page.focus() {
            eprintln!("the page got no keys: {problem}");
        }
        if let Some(sheet) = window.contentView().and_then(|content| sheet(&content)) {
            sheet.setCornerRadius(radius);
            window.invalidateShadow();
        }
    });
    Ok(())
}

/// The glass that the window code of the product has put below the page.
fn sheet(content: &NSView) -> Option<Retained<NSGlassEffectView>> {
    let class = AnyClass::get(c"NSGlassEffectView")?;
    content
        .subviews()
        .iter()
        .find(|view| view.isKindOfClass(class))
        .and_then(|view| view.downcast::<NSGlassEffectView>().ok())
}
