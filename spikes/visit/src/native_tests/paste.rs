//! The paste test on the real computer: a browser, a full-screen window, a
//! terminal and an Electron app. The loop itself is in `rounds.rs`.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use tauri::Manager;

use crate::app::{LAUNCHER, Signal, window};
use crate::cards::{self, ROUNDS};
use crate::desk::Desk;
use crate::guide::Press;
use crate::keeper::{Keeper, Restored};
use crate::marks::{Marks, WORD};
use crate::native::front::{self, Front};
use crate::native::keys::{self, Layout};
use crate::native::{clipboard, panel, system};
use crate::outcome::{Outcome, Value, Verdict};
use crate::plan::{System, Test};
use crate::reader::{self, Reader};
use crate::rounds::{self, Sent, Stage, Stop};

/// How long the launcher may take to appear before the run ends.
const APPEAR: Duration = Duration::from_secs(3);
/// How long a typed letter may take to reach the launcher.
const TYPE: Duration = Duration::from_secs(2);
/// How long the target may take to be in front again.
const RETURN: Duration = Duration::from_secs(1);
/// The target is in front, and it gets this long to give its text field the
/// keyboard again.
const SETTLE: Duration = Duration::from_millis(30);
/// A target that cannot be read during the run gets this long for each paste.
const UNSEEN: Duration = Duration::from_millis(250);
/// How long the page or the terminal may take to answer.
const ANSWER: Duration = Duration::from_secs(1);

/// How often to paste, and who brings the target up.
#[derive(Clone, Copy)]
struct Run {
    test: Test,
    rounds: u32,
    /// Without a person, the target has this long to come up by itself.
    alone: Option<Duration>,
}

pub fn run(desk: &mut Desk, test: Test) -> Outcome {
    let run = Run {
        test,
        rounds: ROUNDS,
        alone: None,
    };
    run_with(desk, run)
}

/// The same for a machine that nobody looks at. It works only where the page or
/// the terminal comes to the front by itself.
pub fn unattended(desk: &Desk, test: Test) -> Outcome {
    let run = Run {
        test,
        rounds: 10,
        alone: Some(Duration::from_secs(40)),
    };
    run_with(desk, run)
}

fn run_with(desk: &Desk, run: Run) -> Outcome {
    #[cfg(target_os = "macos")]
    if !crate::native::permissions::accessibility() {
        return Outcome::stopped("accessibility is off");
    }
    if !prepare_launcher(desk) {
        return Outcome::stopped("the launcher window did not load");
    }
    let app = desk.app.clone();
    let Some(spare) = desk.on_main(move || super::hotkey::register(&app)) else {
        return Outcome::stopped("both hotkeys are taken");
    };
    let heading = cards::heading(System::HERE, run.test, spare);
    let outcome = match Reader::start(desk.random(), &heading) {
        Ok(reader) => {
            let outcome = with_reader(desk, run, spare, Arc::clone(&reader), &heading);
            reader.stop();
            outcome
        }
        Err(_) => Outcome::stopped("no local address"),
    };
    desk.shared().arm(None);
    desk.on_main(|| {
        super::hotkey::unregister();
        panel::hide(LAUNCHER, None);
    });
    set_background(desk, false);
    desk.show_guide();
    outcome.with("spare hotkey", spare)
}

/// Makes the launcher once and keeps it, hidden and loaded.
pub fn prepare_launcher(desk: &Desk) -> bool {
    if desk.app.get_webview_window(LAUNCHER).is_some() {
        return true;
    }
    desk.forget_signals();
    let made = window(&desk.app, LAUNCHER, "launcher")
        .inner_size(832.0, 512.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .build();
    let Ok(launcher) = made else {
        return false;
    };
    desk.loaded(&launcher) && desk.on_main(move || panel::make_launcher(&launcher).is_ok())
}

/// The finished app has no icon in the Dock, which changes how macOS treats its
/// windows. So the test app gives its icon up during a paste test.
fn set_background(desk: &Desk, background: bool) {
    #[cfg(target_os = "macos")]
    {
        let policy = if background {
            tauri::ActivationPolicy::Accessory
        } else {
            tauri::ActivationPolicy::Regular
        };
        // If it fails, the app keeps its icon and the test is still valid.
        let _ = desk.app.set_activation_policy(policy);
    }
    #[cfg(windows)]
    let _ = (desk, background);
}

fn with_reader(desk: &Desk, run: Run, spare: bool, reader: Arc<Reader>, heading: &str) -> Outcome {
    let test = run.test;
    let keeper = loop {
        desk.show(cards::keeping(System::HERE));
        match Keeper::start() {
            Some(keeper) => break keeper,
            None if run.alone.is_none()
                && desk.ask_button(cards::clipboard_not_kept()) == Press::Again => {}
            None => return Outcome::stopped("clipboard could not be kept"),
        }
    };
    let mut terminal = None;
    let opened = match test {
        Test::Browser | Test::FullScreen => {
            let page = reader.url();
            desk.on_main(move || system::open(&page))
        }
        Test::Terminal => match Terminal::open(desk, &reader.url(), heading) {
            Some(window) => {
                terminal = Some(window);
                true
            }
            None => false,
        },
        _ => true,
    };
    let outcome = if opened {
        set_background(desk, true);
        let layout = desk.on_main(Layout::read);
        let mut real = Real {
            desk,
            test,
            spare,
            reader,
            layout,
            front: None,
            written: None,
        };
        match real.wait_for_first_press(run.alone) {
            Some(first) => {
                let marks = Marks::new(desk.random());
                let electron = real.front.and_then(Front::is_electron);
                let tally = rounds::run(&mut real, &marks, run.rounds);
                real.empty(&marks, tally.text.as_deref());
                tally
                    .outcome(&marks)
                    .with("first", Value::Times(vec![first]))
                    .with("Electron", electron.unwrap_or(false))
            }
            None if run.alone.is_some() => Outcome::stopped("the target did not come to the front"),
            None => Outcome::new(Verdict::Skipped),
        }
    } else {
        Outcome::stopped("the target did not open")
    };
    drop(terminal);
    #[cfg(target_os = "macos")]
    let outcome = outcome.with("clipboard reading", clipboard::access());
    outcome.with(
        "clipboard",
        match keeper.restore() {
            Restored::PutBack => "put back",
            Restored::Newer => "newer copy kept",
            Restored::Failed => "NOT PUT BACK",
        },
    )
}

struct Real<'desk> {
    desk: &'desk Desk,
    test: Test,
    spare: bool,
    reader: Arc<Reader>,
    layout: Layout,
    /// The window that gets the text.
    front: Option<Front>,
    /// The state of the clipboard after our last change. None before the first.
    written: Option<i64>,
}

impl Real<'_> {
    fn hide(&self) {
        let back_to = self.front;
        self.desk.on_main(move || panel::hide(LAUNCHER, back_to));
    }

    fn front_now(&self) -> Option<Front> {
        self.desk.on_main(front::front)
    }

    /// Waits until nobody holds a key.
    fn released(&self) -> bool {
        let start = Instant::now();
        while !keys::all_up() {
            if start.elapsed() > RETURN {
                return false;
            }
            sleep(Duration::from_millis(5));
        }
        true
    }

    /// Waits until the target is in front and nobody holds a key.
    fn returned(&self) -> bool {
        let start = Instant::now();
        while start.elapsed() < RETURN {
            if self.front_now() == self.front && keys::all_up() {
                sleep(SETTLE);
                return self.front_now() == self.front && keys::all_up();
            }
            sleep(Duration::from_millis(5));
        }
        false
    }

    /// Waits for the first press in the right window. Returns how long the
    /// launcher took to appear, or None if the owner stopped the test or, without
    /// an owner, if the time is over.
    fn wait_for_first_press(&mut self, alone: Option<Duration>) -> Option<Duration> {
        let start = Instant::now();
        let (test, spare) = (self.test, self.spare);
        let card = |problem| cards::bring_up(System::HERE, test, spare, problem);
        self.desk.forget_answers();
        self.desk.forget_signals();
        self.desk.show(card(None));
        self.desk.shared().arm(Some(0));
        loop {
            if self.desk.pressed() == Some(Press::Stop) {
                return None;
            }
            if let Some(limit) = alone {
                if start.elapsed() > limit {
                    return None;
                }
                if self.has_come_up() {
                    keys::hotkey(spare, || {});
                }
            }
            let pressed = self
                .desk
                .wait(Duration::from_millis(200), |signal| match signal {
                    Signal::Hotkey { at, front } => Some((at, front)),
                    _ => None,
                });
            let Some((pressed, front)) = pressed else {
                continue;
            };
            let first = front.and_then(|_| {
                self.desk.wait(APPEAR, |signal| match signal {
                    Signal::Drawn { round: 0, at } => Some(at - pressed),
                    _ => None,
                })
            });
            self.front = front;
            // The launcher takes the end of the key press, as it does when a person
            // types something next.
            self.released();
            self.hide();
            let problem = self.problem(front);
            if problem.is_none() && first.is_some() {
                self.reader.begin();
                self.desk.shared().arm(Some(0));
                return first;
            }
            self.desk.show(card(problem));
            // The other window may cover the reason.
            self.desk.show_guide();
        }
    }

    /// Whether the page or the terminal is there and waits for keys.
    fn has_come_up(&self) -> bool {
        match self.test {
            Test::Terminal => self.reader.connected(),
            _ => self.reader.wait_for_keyboard(Duration::ZERO),
        }
    }

    /// Why a window is not the one the test needs. The launcher is hidden again,
    /// so the page and the terminal can say themselves whether they get the keys.
    fn problem(&mut self, front: Option<Front>) -> Option<&'static str> {
        let Some(front) = front else {
            return Some(cards::NOT_IN_OUR_WINDOW);
        };
        if self.test == Test::Electron && front.is_electron() == Some(false) {
            return Some(cards::NOT_ELECTRON);
        }
        if !self.returned() {
            return Some(cards::LET_GO);
        }
        match self.test {
            Test::Electron => (!self.is_empty()).then_some(cards::NOT_EMPTY),
            Test::Terminal if !self.reader.connected() => Some(cards::NOT_CONNECTED),
            Test::Terminal => (!self.is_the_terminal()).then_some(cards::NOT_IN_THE_TERMINAL),
            _ if !self.reader.wait_for_keyboard(ANSWER) => Some(cards::NOT_IN_THE_FIELD),
            Test::FullScreen if !front.is_full_screen() => Some(cards::NOT_FULL_SCREEN),
            _ => None,
        }
    }

    /// Presses an arrow key and looks whether it reaches our program, because another
    /// terminal could be in front. There the key moves the cursor at most.
    fn is_the_terminal(&self) -> bool {
        self.reader.begin();
        keys::right();
        self.reader.wait(ANSWER, |text| {
            text.ends_with("\x1b[C") || text.ends_with("\x1bOC")
        })
    }

    /// Selects everything in the target and copies it. None if nothing was copied.
    fn copy_all(&mut self) -> Option<String> {
        if !self.returned() {
            return None;
        }
        let before = clipboard::changes();
        keys::select_all(self.layout);
        sleep(Duration::from_millis(100));
        keys::copy(self.layout);
        // Else the next paste would replace what is selected.
        keys::right();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(800) {
            if clipboard::changes() != before {
                // The app may still be adding other forms of the text.
                sleep(Duration::from_millis(100));
                let text = clipboard::read();
                // Marked as ours again, so that the keeper puts the old content back.
                self.written = clipboard::write_test("");
                return text;
            }
            sleep(Duration::from_millis(20));
        }
        None
    }

    /// Whether the Electron app has an empty text field. Some editors copy an
    /// empty line when nothing is selected, so spaces do not count.
    fn is_empty(&mut self) -> bool {
        self.copy_all().is_none_or(|text| text.trim().is_empty())
    }

    /// Takes our text out of the Electron app, if there is nothing else.
    fn empty(&mut self, marks: &Marks, text: Option<&str>) {
        if self.test == Test::Electron
            && text.is_some_and(|text| marks.only_ours(text))
            && self.returned()
        {
            keys::select_all(self.layout);
            sleep(Duration::from_millis(100));
            if self.front_now() == self.front {
                keys::delete();
            }
        }
    }

    /// Whether the owner pressed the hotkey to stop.
    fn asked_to_stop(&self) -> bool {
        std::iter::from_fn(|| self.desk.next_signal())
            .any(|signal| matches!(signal, Signal::Hotkey { .. }))
    }
}

impl Stage for Real<'_> {
    fn show(&mut self, round: u32) -> Result<Duration, Stop> {
        if self.asked_to_stop() {
            return Err(Stop::Asked);
        }
        self.desk.shared().arm(Some(round));
        let mut started = Instant::now();
        keys::hotkey(self.spare, || started = Instant::now());

        let mut presses = 0;
        let mut drawn = None;
        let both = self.desk.wait(APPEAR, |signal| {
            match signal {
                Signal::Hotkey { .. } => presses += 1,
                Signal::Drawn {
                    round: at_round,
                    at,
                } if at_round == round => drawn = Some(at),
                _ => {}
            }
            (presses > 0).then_some(drawn).flatten()
        });
        let Some(drawn) = both else {
            return Err(Stop::NotShown);
        };
        if presses > 1 {
            return Err(Stop::Asked);
        }
        if !self.desk.on_main(|| panel::has_keyboard(LAUNCHER)) {
            return Err(Stop::NotShown);
        }
        Ok(drawn - started)
    }

    fn type_word(&mut self, round: u32) -> Result<(), Stop> {
        let mut typed = String::new();
        for letter in WORD.chars() {
            keys::letter(letter);
            typed.push(letter);
            // Each letter has to arrive before the next one is sent, so at most
            // one can end up in another window.
            let arrived = self.desk.wait(TYPE, |signal| match signal {
                Signal::Hotkey { .. } => Some(Err(Stop::Asked)),
                Signal::Typed { round: at, text } if at == round && text == typed => Some(Ok(())),
                _ => None,
            });
            arrived.unwrap_or(Err(Stop::NotTyped))?;
        }
        if !self.desk.on_main(|| panel::has_keyboard(LAUNCHER)) {
            return Err(Stop::OtherWindow);
        }
        keys::enter();
        let entered = self.desk.wait(TYPE, |signal| match signal {
            Signal::Hotkey { .. } => Some(Err(Stop::Asked)),
            Signal::Entered { round: at } if at == round => Some(Ok(())),
            _ => None,
        });
        entered.unwrap_or(Err(Stop::NotTyped))
    }

    fn paste(&mut self, text: &str) -> Sent {
        if self
            .written
            .is_some_and(|ours| ours != clipboard::changes())
        {
            return Sent::NewClipboard;
        }
        let Some(ours) = clipboard::write_test(text) else {
            self.hide();
            return Sent::Left;
        };
        self.written = Some(ours);
        self.hide();
        if !self.returned() {
            return Sent::Left;
        }
        if clipboard::changes() != ours {
            return Sent::NewClipboard;
        }
        keys::paste(self.layout);
        Sent::Sent
    }

    fn arrived(&mut self, marks: &Marks, round: u32) -> bool {
        if self.test == Test::Electron {
            sleep(UNSEEN);
            return true;
        }
        // A terminal may ask before the first paste, and the owner answers.
        let limit = match (self.test, round) {
            (Test::Terminal, 1) => Duration::from_secs(30),
            _ => Duration::from_secs(3),
        };
        self.reader.wait(limit, |text| marks.arrived(text, round))
    }

    fn text(&mut self) -> Option<String> {
        self.hide();
        if self.test == Test::Electron {
            return self.copy_all();
        }
        // A paste that arrives twice shows a moment later.
        sleep(UNSEEN);
        Some(self.reader.text())
    }

    fn progress(&mut self, done: u32, total: u32) {
        self.desk
            .show(cards::pasting(System::HERE, self.spare, done, total));
    }
}

/// A terminal window that runs a small program in the bundled Node. The program
/// ends by itself when nobody answers anymore.
struct Terminal {
    files: Vec<PathBuf>,
}

impl Terminal {
    fn open(desk: &Desk, address: &str, heading: &str) -> Option<Self> {
        let folder = desk.store.folder().ok()?;
        let here = std::env::current_exe().ok()?;
        let node = crate::programs::Programs::beside(&here)?.node;
        let script = folder.join("terminal.mjs");
        std::fs::write(&script, reader::TERMINAL).ok()?;
        // Only macOS gets the second file, which tells Terminal what to run.
        let start = folder.join("Sneck test.command");
        let terminal = Self {
            files: vec![script.clone(), start.clone()],
        };
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            let quoted = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
            let line = format!(
                "#!/bin/sh\nexec {} {} {} {}\n",
                quoted(node.to_str()?),
                quoted(script.to_str()?),
                quoted(address),
                quoted(heading)
            );
            std::fs::write(&start, line).ok()?;
            std::fs::set_permissions(&start, std::fs::Permissions::from_mode(0o700)).ok()?;
            let opened = std::process::Command::new("/usr/bin/open")
                .args(["-a", "Terminal"])
                .arg(&start)
                .status();
            if !opened.is_ok_and(|status| status.success()) {
                return None;
            }
        }
        #[cfg(windows)]
        {
            let mut command = std::process::Command::new(node);
            command.arg(&script).args([address, heading]);
            system::start_in_terminal(&mut command).ok()?;
        }
        Some(terminal)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        for file in &self.files {
            let _ = std::fs::remove_file(file);
        }
    }
}
