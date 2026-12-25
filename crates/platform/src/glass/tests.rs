use std::fs;
use std::path::PathBuf;

use sneck_contracts::capability::Look;
use tempfile::TempDir;

use super::note::{CRASHED, NO_NOTE};
use super::*;

const ONE: WindowHandle = WindowHandle(1);
const TWO: WindowHandle = WindowHandle(2);

/// A look of the system in which nothing speaks against glass.
const NOW: Look = Look {
    theme: Theme::Dark,
    scheduled: false,
    reduced_motion: false,
    more_contrast: false,
    less_transparency: false,
    clock_24: true,
    material: Material::Solid,
};

type Call = Box<dyn FnOnce(bool) + Send>;

/// What a Mac would have done, in this order, and what it answers.
struct Record {
    steps: Vec<String>,
    version: (u32, u32),
    has_glass: bool,
    shown: Vec<WindowHandle>,
    /// Closed, so that nothing finds them.
    closed: Vec<WindowHandle>,
    glass_fails: bool,
    waiting: Vec<Call>,
}

#[derive(Clone)]
struct Fake {
    record: Arc<Mutex<Record>>,
    note: PathBuf,
}

impl Fake {
    fn record(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap()
    }

    fn step(&self, window: WindowHandle, what: &str) -> Answer<()> {
        let note = if self.note.exists() { ", noted" } else { "" };
        let mut record = self.record();
        if record.closed.contains(&window) {
            return Err(CapabilityError::failed("The window is gone"));
        }
        record.steps.push(format!("{} {what}{note}", window.0));
        Ok(())
    }
}

impl Native for Fake {
    fn system(&self) -> (System, (u32, u32)) {
        (System::Macos, self.record().version)
    }

    fn has_glass(&self) -> bool {
        self.record().has_glass
    }

    fn is_shown(&self, window: WindowHandle) -> Answer<bool> {
        let record = self.record();
        if record.closed.contains(&window) {
            return Err(CapabilityError::failed("The window is gone"));
        }
        Ok(record.shown.contains(&window))
    }

    fn make_panel(&self, window: WindowHandle) -> Answer<()> {
        self.step(window, "panel")
    }

    fn set_ground(&self, window: WindowHandle, material: Material, _: Theme) -> Answer<()> {
        if material == Material::Glass && self.record().glass_fails {
            return Err(CapabilityError::failed("There is no view for it"));
        }
        self.step(
            window,
            match material {
                Material::Glass => "glass",
                Material::Solid => "solid",
            },
        )
    }

    fn show(&self, window: WindowHandle) -> Answer<()> {
        self.step(window, "show")?;
        self.record().shown.push(window);
        Ok(())
    }

    fn hide(&self, window: WindowHandle) -> Answer<()> {
        self.step(window, "hide")?;
        self.record().shown.retain(|other| *other != window);
        Ok(())
    }

    fn when_drawn(&self, _: WindowHandle, call: Call) {
        self.record().waiting.push(call);
    }
}

struct Desk {
    folder: TempDir,
    fake: Fake,
    glass: Glass,
}

impl Desk {
    fn new(wanted: bool) -> Self {
        Self::in_folder(TempDir::new().unwrap(), wanted)
    }

    fn in_folder(folder: TempDir, wanted: bool) -> Self {
        let fake = Fake {
            record: Arc::new(Mutex::new(Record {
                steps: Vec::new(),
                version: (26, 5),
                has_glass: true,
                shown: Vec::new(),
                closed: Vec::new(),
                glass_fails: false,
                waiting: Vec::new(),
            })),
            note: folder.path().join("glass-not-drawn-yet.txt"),
        };
        Self {
            glass: Glass::with(fake.clone(), folder.path(), wanted),
            fake,
            folder,
        }
    }

    /// Ends the program without any warning, and starts it again.
    fn crash(self, wanted: bool) -> Self {
        let Self {
            folder,
            fake,
            glass,
        } = self;
        drop((fake, glass));
        Self::in_folder(folder, wanted)
    }

    fn open(&self, window: WindowHandle) -> Material {
        self.open_at(window, NOW)
    }

    fn open_at(&self, window: WindowHandle, now: Look) -> Material {
        let mut told = None;
        let look = self
            .glass
            .open(window, now, |look| {
                self.fake.step(window, "told").unwrap();
                told = Some(look);
            })
            .unwrap();
        assert_eq!(told, Some(look), "the page and the launcher know the same");
        look.material
    }

    fn change(&self, window: WindowHandle, now: Look) -> Material {
        let tell = |_| self.fake.step(window, "told").unwrap();
        self.glass.change(window, now, tell).unwrap().material
    }

    /// Every window that waits for its first drawing gets this answer.
    fn drawn(&self, drawn: bool) {
        let waiting = std::mem::take(&mut self.fake.record().waiting);
        for call in waiting {
            call(drawn);
        }
    }

    fn steps(&self) -> Vec<String> {
        std::mem::take(&mut self.fake.record().steps)
    }

    fn noted(&self) -> bool {
        self.fake.note.exists()
    }

    /// Puts something in the place of the note that nobody can remove as a file.
    fn block_note(&self) {
        let _ = fs::remove_file(&self.fake.note);
        fs::create_dir(&self.fake.note).unwrap();
    }
}

#[test]
fn the_note_comes_first_and_the_window_last() {
    let desk = Desk::new(true);
    assert!(!desk.noted(), "the start alone writes nothing");
    desk.glass.prepare(ONE).unwrap();
    assert_eq!(desk.open(ONE), Material::Glass);
    assert_eq!(
        desk.steps(),
        [
            "1 panel",
            "1 solid",
            "1 glass, noted",
            "1 told, noted",
            "1 show, noted"
        ]
    );
    desk.drawn(true);
    assert!(!desk.noted());

    // The rest of the run needs no note.
    desk.glass.hide(ONE).unwrap();
    assert_eq!(desk.open(ONE), Material::Glass);
    assert_eq!(desk.steps(), ["1 hide", "1 glass", "1 told", "1 show"]);
    assert!(desk.fake.record().waiting.is_empty());
}

#[test]
fn glass_needs_the_system_the_setting_and_a_look_that_allows_it() {
    type Against = fn(&mut Record, &mut Look);
    let cases: [(&str, bool, Against); 6] = [
        ("setting", false, |_, _| {}),
        ("system", true, |record, _| record.has_glass = false),
        ("version", true, |record, _| record.version = (15, 7)),
        ("transparency", true, |_, now| now.less_transparency = true),
        ("contrast", true, |_, now| now.more_contrast = true),
        ("panel without a view", true, |record, _| {
            record.glass_fails = true;
        }),
    ];
    for (name, wanted, against) in cases {
        let desk = Desk::new(wanted);
        let mut now = NOW;
        against(&mut desk.fake.record(), &mut now);
        assert_eq!(desk.open_at(ONE, now), Material::Solid, "{name}");
        assert!(!desk.noted(), "{name}");
        assert_eq!(desk.glass.message(), None, "{name}");
        let steps = desk.steps();
        let without_note: Vec<_> = steps.iter().map(|step| &step[..6]).collect();
        assert_eq!(without_note, ["1 soli", "1 told", "1 show"], "{name}");
    }
}

#[test]
fn an_open_window_changes_in_both_directions() {
    let desk = Desk::new(true);
    desk.open(ONE);
    desk.drawn(true);
    desk.steps();
    let less = Look {
        less_transparency: true,
        ..NOW
    };
    assert_eq!(desk.change(ONE, less), Material::Solid);
    assert_eq!(desk.change(ONE, NOW), Material::Glass);
    desk.glass.switch(false);
    assert_eq!(desk.change(ONE, NOW), Material::Solid);
    assert_eq!(
        desk.steps(),
        [
            "1 solid", "1 told", "1 glass", "1 told", "1 solid", "1 told"
        ]
    );
}

#[test]
fn a_window_that_gets_its_first_glass_while_open_is_noted_too() {
    let desk = Desk::new(false);
    desk.open(ONE);
    desk.steps();
    desk.glass.switch(true);
    assert_eq!(desk.change(ONE, NOW), Material::Glass);
    assert_eq!(desk.steps(), ["1 glass, noted", "1 told, noted"]);
    desk.drawn(true);
    assert!(!desk.noted());
}

#[test]
fn a_hidden_window_waits_for_its_next_opening() {
    let desk = Desk::new(true);
    assert_eq!(desk.change(ONE, NOW), Material::Glass);
    assert!(desk.steps().is_empty());
    assert!(!desk.noted());
}

#[test]
fn a_crash_leads_to_solid_windows_until_the_person_tries_again() {
    let desk = Desk::new(true);
    desk.open(ONE);
    let desk = desk.crash(true);
    assert_eq!(desk.open(ONE), Material::Solid);
    assert_eq!(desk.glass.message(), Some(CRASHED));
    assert_eq!(desk.glass.message(), None, "it says so once");
    assert!(desk.noted(), "the setting is not off yet");

    // The setting could not be saved, so the next start says it again.
    let desk = desk.crash(true);
    assert_eq!(desk.open(ONE), Material::Solid);
    assert_eq!(desk.glass.message(), Some(CRASHED));
    desk.glass.switch(false);
    assert!(!desk.noted());

    let desk = desk.crash(false);
    assert_eq!(desk.open(ONE), Material::Solid);
    assert_eq!(desk.glass.message(), None);
    desk.glass.switch(true);
    assert_eq!(desk.change(ONE, NOW), Material::Glass);
    assert!(desk.noted(), "this attempt is noted as well");
    desk.drawn(true);
    assert!(!desk.noted());
}

#[test]
fn switching_it_off_after_a_crash_takes_the_message_back() {
    let desk = Desk::new(true);
    desk.open(ONE);
    let desk = desk.crash(true);
    desk.glass.switch(true);
    assert!(desk.noted(), "nothing changed");
    desk.glass.switch(false);
    assert_eq!(desk.glass.message(), None);
}

#[test]
fn a_note_counts_only_while_the_person_wants_glass() {
    let desk = Desk::new(true);
    desk.open(ONE);
    let desk = desk.crash(false);
    assert!(!desk.noted());
    assert_eq!(desk.glass.message(), None);
}

#[test]
fn a_window_that_was_never_drawn_leaves_no_note() {
    type End = fn(&Desk);
    let ends: [(&str, End); 6] = [
        ("hidden", |desk| desk.glass.hide(ONE).unwrap()),
        ("reported", |desk| desk.drawn(false)),
        ("quit", |desk| desk.glass.quit()),
        ("switched off", |desk| {
            desk.glass.switch(false);
            desk.change(ONE, NOW);
        }),
        ("closed", |desk| {
            desk.fake.record().closed.push(ONE);
            desk.glass.hide(ONE).unwrap_err();
        }),
        ("closed and changed", |desk| {
            desk.fake.record().closed.push(ONE);
            desk.glass.change(ONE, NOW, |_| {}).unwrap_err();
            desk.drawn(false);
        }),
    ];
    for (name, end) in ends {
        let desk = Desk::new(true);
        desk.open(ONE);
        assert!(desk.noted(), "{name}");
        end(&desk);
        assert!(!desk.noted(), "{name}");
        let desk = desk.crash(true);
        assert_eq!(desk.open(ONE), Material::Glass, "{name}");
    }
}

#[test]
fn a_late_report_belongs_to_its_own_attempt() {
    let desk = Desk::new(true);
    desk.open(ONE);
    let late = desk.fake.record().waiting.pop().unwrap();
    desk.glass.hide(ONE).unwrap();
    desk.open(ONE);
    late(true);
    assert!(desk.noted(), "the second attempt is not over");
    desk.drawn(true);
    assert!(!desk.noted());
}

#[test]
fn the_note_stays_until_one_of_two_windows_is_drawn() {
    let desk = Desk::new(true);
    desk.open(ONE);
    desk.open(TWO);
    desk.glass.hide(ONE).unwrap();
    assert!(desk.noted(), "the second one is still to be drawn");
    desk.glass.hide(TWO).unwrap();
    assert!(!desk.noted());
    desk.open(ONE);
    desk.open(TWO);
    let first = desk.fake.record().waiting.remove(2);
    first(true);
    assert!(!desk.noted());
}

#[test]
fn opening_twice_is_one_attempt() {
    let desk = Desk::new(true);
    desk.open(ONE);
    desk.open(ONE);
    desk.glass.hide(ONE).unwrap();
    assert!(!desk.noted());
}

#[test]
fn without_a_note_there_is_no_glass() {
    let desk = Desk::new(true);
    fs::remove_dir(desk.folder.path()).unwrap();
    assert_eq!(desk.open(ONE), Material::Solid);
    assert_eq!(desk.steps(), ["1 solid", "1 told", "1 show"]);
    assert_eq!(desk.glass.message(), Some(NO_NOTE));
    assert_eq!(desk.open(ONE), Material::Solid);
    assert_eq!(desk.glass.message(), None, "it says so once");

    // Once the folder is back, the person can switch the glass on again.
    fs::create_dir(desk.folder.path()).unwrap();
    desk.glass.switch(false);
    desk.glass.switch(true);
    assert_eq!(desk.open(ONE), Material::Glass);
}

#[test]
fn a_note_that_cannot_be_removed_does_not_change_this_run() {
    let desk = Desk::new(true);
    desk.open(ONE);
    desk.block_note();
    desk.drawn(true);
    assert_eq!(desk.open(ONE), Material::Glass);
    assert!(desk.noted());

    // As soon as it can be removed, it is.
    fs::remove_dir(&desk.fake.note).unwrap();
    fs::write(&desk.fake.note, "").unwrap();
    desk.open(ONE);
    assert!(!desk.noted());
}

#[test]
fn a_note_that_stays_for_ever_keeps_the_windows_solid() {
    let desk = Desk::new(true);
    desk.block_note();
    let desk = desk.crash(true);
    assert_eq!(desk.glass.message(), Some(CRASHED));
    desk.glass.switch(false);
    assert_eq!(desk.glass.message(), None);
    desk.glass.switch(true);
    assert_eq!(desk.open(ONE), Material::Solid);
    assert_eq!(desk.glass.message(), Some(NO_NOTE));
}

#[test]
fn whatever_is_in_the_note_counts_the_same() {
    for words in [&b""[..], b"\n\n\n", &[0xff, 0x00, 0xfe], &[b'x'; 100_000]] {
        let desk = Desk::new(true);
        fs::write(&desk.fake.note, words).unwrap();
        let desk = desk.crash(true);
        assert_eq!(desk.open(ONE), Material::Solid);
        assert_eq!(desk.glass.message(), Some(CRASHED));
    }
}

#[test]
fn another_sneck_that_draws_right_now_has_not_crashed() {
    let desk = Desk::new(true);
    desk.open(ONE);
    let second = Glass::with(desk.fake.clone(), desk.folder.path(), true);
    assert_eq!(second.message(), None);
    assert_eq!(second.look(NOW).material, Material::Solid);
    second.switch(false);
    second.quit();
    assert!(desk.noted(), "the note belongs to the first one");
    second.switch(true);
    assert_eq!(second.look(NOW).material, Material::Solid);
    assert_eq!(second.message(), None);
    desk.drawn(true);
    assert!(!desk.noted());
}

#[test]
fn two_that_start_together_do_not_take_the_note_from_each_other() {
    let desk = Desk::new(true);
    let second = Glass::with(desk.fake.clone(), desk.folder.path(), true);
    desk.open(ONE);
    let look = second.open(TWO, NOW, |_| {}).unwrap();
    assert_eq!(look.material, Material::Solid);
    second.quit();
    assert!(desk.noted());
}

#[test]
fn a_window_that_is_gone_is_an_error_and_writes_nothing() {
    let desk = Desk::new(true);
    desk.fake.record().closed.push(ONE);
    let tell = |_| panic!("nobody is there to be told");
    desk.glass.open(ONE, NOW, tell).unwrap_err();
    desk.glass.change(ONE, NOW, tell).unwrap_err();
    desk.glass.hide(ONE).unwrap_err();
    desk.glass.prepare(ONE).unwrap_err();
    assert!(!desk.noted());
}

#[test]
fn a_window_that_closes_while_the_page_is_told_leaves_no_note() {
    let desk = Desk::new(true);
    let tell = |_| desk.fake.record().closed.push(ONE);
    desk.glass.open(ONE, NOW, tell).unwrap_err();
    assert!(!desk.noted());
}

#[test]
fn the_page_may_ask_while_it_is_told() {
    let desk = Desk::new(true);
    desk.glass
        .open(ONE, NOW, |_| assert_eq!(desk.glass.message(), None))
        .unwrap();
}

/// The styles for glass bring this token. Until they are here, there is nothing
/// to compare.
#[test]
fn the_page_has_the_same_corners() {
    let tokens = include_str!("../../../../apps/desktop/ui/src/style/tokens.css");
    if let Some((_, after)) = tokens.split_once("--sneck-glass-radius-window:") {
        let value = after.split(';').next().unwrap().trim();
        assert_eq!(value, format!("{RADIUS}px"));
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn elsewhere_every_function_says_that_there_is_no_glass() {
    let folder = TempDir::new().unwrap();
    let glass = Glass::start(folder.path(), true);
    let tell = |_| panic!("the launcher shows this window itself");
    let unsupported =
        |answer: Answer<()>| assert!(matches!(answer, Err(CapabilityError::Unsupported(_))));
    unsupported(glass.prepare(ONE));
    unsupported(glass.open(ONE, NOW, tell).map(drop));
    unsupported(glass.change(ONE, NOW, tell).map(drop));
    unsupported(glass.hide(ONE));
    glass.quit();
    assert!(!can_draw());
    assert_eq!(glass.look(NOW).material, Material::Solid);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}
