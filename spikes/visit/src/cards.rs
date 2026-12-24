//! Every word the guide shows.

use crate::first::Miss;
use crate::guide::{Card, Press, Tone};
use crate::keeper::Refused;
use crate::outcome::{Outcome, Verdict};
use crate::plan::{System, Test};

/// How often each paste test pastes.
pub const ROUNDS: u32 = 50;

/// The names of the keys, which depend on the system and on whether the usual
/// hotkey was free.
pub fn hotkey(system: System, spare: bool) -> &'static str {
    match (system, spare) {
        (System::Macos, false) => "Option+Space",
        (System::Macos, true) => "Control+Option+Space",
        (_, false) => "Alt+Space",
        (_, true) => "Ctrl+Alt+Space",
    }
}

fn full_screen(system: System) -> &'static str {
    match system {
        System::Macos => "Control+Command+F",
        _ => "F11",
    }
}

fn computer(system: System) -> &'static str {
    match system {
        System::Macos => "Mac",
        _ => "PC",
    }
}

/// The way back from the page, which may cover the whole screen.
fn leave_full_screen(system: System) -> String {
    format!(
        "Leave full screen with {} and go back to Sneck",
        full_screen(system)
    )
}

fn start(card: Card) -> Card {
    card.button(Press::Start, "Start")
        .button(Press::Skip, "Skip")
}

/// What a test does and what the owner has to do for it, before it starts.
/// `updated` says that the app has been replaced since the visit began.
pub fn intro(system: System, test: Test, updated: bool) -> Card {
    const CLIPBOARD: &str = "The clipboard, for a minute. What you had copied is put back, and clipboard managers are told to skip the test text.";
    const CLIPBOARD_IN_ELECTRON: &str = "The clipboard, for a minute. What you had copied is put back. To look whether the text area is empty and to read the test text back, the test selects and copies everything in the field you clicked. So a clipboard manager may keep that. In the document the test text is deleted at the end.";
    let hotkey = hotkey(system, false);
    let paste = |title: &str, first: &str, changes: &str| {
        Card::new(title)
            .text(first)
            .text(format!(
                "You press {hotkey} once. Then the app opens the launcher, types, hides it and pastes {ROUNDS} times by itself. That takes about a minute, and you keep your hands off meanwhile."
            ))
            .changes(changes)
    };
    let card = match test {
        Test::Permissions => Card::new("Give two permissions")
            .text("macOS asks for two permissions. The update test later shows whether they last.")
            .step("Accessibility: switch Sneck on in System Settings. The other tests need it to press keys.")
            .step("Automation: choose Allow when macOS asks whether Sneck may control Finder. The test then asks Finder how many windows are open, and keeps only whether it answered.")
            .changes("Both permissions stay, because the finished app needs them too. You can take them back in System Settings. A test key is saved in your keychain. It opens nothing, and the last step removes it."),
        Test::Programs => Card::new("Start the bundled programs")
            .text(match system {
                System::Windows => "Starts Node, esbuild and a small native module, and lets Windows read a word in a picture that the app draws. It also reads whether Smart App Control is on.",
                System::Macos => "Starts Node, esbuild and a small native module. It also looks which kinds of signing certificates you have, and keeps only yes or no.",
                System::Other => "Starts Node, esbuild and a small native module.",
            })
            .text("You do not have to do anything.")
            .changes("Nothing."),
        Test::Browser => paste(
            "Paste into the browser",
            "Opens a test page from this computer in your usual browser.",
            CLIPBOARD,
        )
        .note(
            Tone::Warning,
            format!(
                "First quit other launchers and any other app that opens with {hotkey}. Otherwise both open at once, and the paste tests fail because of that."
            ),
        ),
        Test::FullScreen => paste(
            "Paste into a full-screen window",
            "Uses the same test page, with the browser window in full screen.",
            CLIPBOARD,
        )
        .text(format!("The page says when the test is over. {}.", leave_full_screen(system))),
        Test::Terminal => paste(
            "Paste into the terminal",
            "Opens a new terminal window with a small program that only waits for text.",
            CLIPBOARD,
        ),
        Test::Electron => paste(
            "Paste into an Electron app",
            "Needs an app that is built with Electron, such as Visual Studio Code or Obsidian. If you have none, skip this.",
            CLIPBOARD_IN_ELECTRON,
        ),
        Test::Overlay => Card::new("Click through a window")
            .text("Covers each screen with a see-through window and clicks five times below it.")
            .text("Hands off the mouse for a few seconds. Then you answer one question.")
            .changes("The place of the pointer, which is put back."),
        Test::Reminder => Card::new("Get a notification after a short sleep")
            .text(format!(
                "Optional, about 3 minutes. The app sets a notification that comes after 60 seconds. You put the {} to sleep before that and wake it after 2 minutes.",
                computer(system)
            ))
            .text(match system {
                System::Windows => "It tests a short sleep only. Windows drops a notification that it could not show within 5 minutes, so the finished app will not rely on it for longer ones.",
                _ => "It tests a short sleep only.",
            })
            .changes(match system {
                System::Macos => "macOS asks whether Sneck may send notifications, and keeps your answer. The test notification is removed afterwards.",
                _ => "Nothing that stays. A first notification without a sound comes right away. Both are removed afterwards.",
            }),
        Test::Update if system == System::Windows && updated => Card::new("The update is in")
            .text("The new build is running, and your results are still here. You only answer one question.")
            .changes("Nothing."),
        Test::Update if updated => Card::new("Look at the updated app")
            .text("The update is in. The app now checks whether both permissions and the test key still work. It asks macOS in a way that shows no question, and asks Finder how many windows are open.")
            .text("Then you answer one question.")
            .changes("Nothing."),
        Test::Update => Card::new("Update the app")
            .text("Replaces this test app with its second build, through the install script you used before. The new build opens by itself and goes on here.")
            .changes("The installed app. Your results are saved first."),
        Test::Lock => Card::new("Lock the screen")
            .text("This is the last test. It locks your screen right away, and you unlock it as usual.")
            .changes("Nothing. Your apps stay open."),
    };
    start(card)
}

pub fn wait_for_accessibility() -> Card {
    Card::new("Switch Sneck on")
        .step("Open System Settings, Privacy & Security, Accessibility.")
        .step("Switch Sneck on. This page goes on by itself.")
        .button(Press::OpenSettings, "Open the settings")
        .button(Press::Skip, "Skip")
}

pub fn wait_for_finder() -> Card {
    Card::new("Allow Sneck to ask Finder").step("Choose Allow in the question that macOS shows.")
}

pub fn working(test: Test) -> Card {
    Card::new(test.name()).text("Working. This takes a few seconds.")
}

/// What the owner does before the first press of the hotkey.
pub fn bring_up(system: System, test: Test, spare: bool, problem: Option<&str>) -> Card {
    let press = format!(
        "Press {} and keep your hands off. Pressing it again stops the test.",
        hotkey(system, spare)
    );
    let card = match test {
        Test::Browser => Card::new("Click into the test page").step("Click into the text field of the page that has just opened."),
        Test::FullScreen => Card::new("Make the browser full screen")
            .step(format!("Bring up the test page and press {}.", full_screen(system)))
            .step("Click into its text field."),
        Test::Terminal => Card::new("Click into the terminal")
            .step("Click into the terminal window that has just opened.")
            .step("If the terminal later asks whether to paste, choose to paste. It is the test text."),
        _ => Card::new("Click into an Electron app")
            .step("Open a new, empty document or note. Do not use a chat, so that nobody gets the test text by accident.")
            .step("Click into its empty text area. Everything in that field is copied for a moment, to see whether it is empty."),
    };
    let card = card
        .step(press)
        .text(match test {
            Test::FullScreen => format!(
                "The page says when the test is over. {}.",
                leave_full_screen(system)
            ),
            _ => "This window comes back when the test is over.".to_owned(),
        })
        .button(Press::Stop, "Stop this test");
    match problem {
        Some(problem) => card.note(Tone::Warning, problem),
        None => card,
    }
}

pub fn pasting(system: System, spare: bool, done: u32, total: u32) -> Card {
    Card::new("Hands off, please")
        .text(format!(
            "The app is typing and pasting. Press {} to stop.",
            hotkey(system, spare)
        ))
        .progress(done, total)
}

/// What the test page and the test terminal tell the owner. They may cover this
/// window, so they have to say everything.
pub fn heading(system: System, test: Test, spare: bool) -> String {
    let press = format!("then press {}", hotkey(system, spare));
    match test {
        Test::FullScreen => format!(
            "Press {} for full screen, click into this field, {press}",
            full_screen(system)
        ),
        Test::Terminal => format!("Click into this window, {press}"),
        _ => format!("Click into this field, {press}"),
    }
}

/// What the test page shows when the test is over. It may be in full screen then and
/// cover this window.
pub fn over(system: System, test: Test) -> String {
    match test {
        Test::FullScreen => format!("The test is over. {}", leave_full_screen(system)),
        _ => "The test is over. Go back to Sneck".to_owned(),
    }
}

/// Why a first press did not start the run. `word_pasted` says that the test has
/// already pasted its first word into a document.
pub fn missed(system: System, miss: Miss, word_pasted: bool) -> String {
    let why = why_missed(system, miss);
    // This one speaks of the word itself.
    if !word_pasted || miss == Miss::NotCopied {
        return why.to_owned();
    }
    format!(
        "{why} If a document holds a word that starts with sneck-, go on there or delete the word."
    )
}

fn why_missed(system: System, miss: Miss) -> &'static str {
    match miss {
        Miss::NotShown => {
            "The launcher did not appear. Press the hotkey again. If that happens twice, the test has failed."
        }
        Miss::NoKeyboard => {
            "The launcher appeared, but another window kept the keyboard. Press the hotkey again. If that happens twice, the test has failed."
        }
        Miss::NotBack => {
            "The other window did not come back after the launcher was hidden. Click into it and press the hotkey again. If that happens twice, the test has failed."
        }
        Miss::KeyboardNotBack => {
            "The page came back, but its text field did not get the keyboard back. Click into it and press the hotkey again. If that happens twice, the test has failed."
        }
        Miss::OurWindow => "This window was still in front. Click into the other one first.",
        Miss::KeyHeld => "A key was still down. Let go of all keys and press the hotkey again.",
        Miss::NotElectron => {
            "That app is not built with Electron. Try another one, or stop this test."
        }
        Miss::NotInTheField => {
            "The text field of the test page did not have the keyboard. Click into it first."
        }
        Miss::NotFullScreen => "The browser window was not in full screen yet.",
        Miss::NotConnected => {
            "The program in the terminal has not started yet. Wait until its text appears."
        }
        Miss::NotInTheTerminal => {
            "Another window had the keyboard. Click into the terminal window that the test has opened."
        }
        Miss::NotEmpty => {
            "That text area was not empty, so nothing was pasted into it. Use an empty one."
        }
        Miss::NotCopied => {
            "The test pasted one word and could not copy it back. If you see a word that starts with sneck-, delete it. Then use another empty document."
        }
        Miss::JustCopied => {
            "The clipboard changed after the test had started. If you copied something, Sneck keeps that now and puts it back at the end. Press the hotkey again."
        }
        Miss::IconGone => match system {
            System::Macos => {
                "The other window lost the front when the icon of Sneck left the Dock. That happens only once. Click into it and press the hotkey again."
            }
            _ => "The other window lost the front. Click into it and press the hotkey again.",
        },
        Miss::NotKept => {
            "You copied something that Sneck cannot keep. Copy a short text anywhere, then press the hotkey again."
        }
        Miss::ClipboardBusy => {
            "Another app is using the clipboard. Wait a moment and press the hotkey again."
        }
    }
}

/// Shown while the clipboard is kept, which macOS may ask about.
pub fn keeping(system: System) -> Card {
    let card = Card::new("Getting ready");
    match system {
        System::Macos => card.text("If macOS asks whether Sneck may paste from another app, allow it. Sneck keeps what you had copied to put it back."),
        _ => card.text("This takes a moment."),
    }
}

pub fn clipboard_not_kept(why: Refused) -> Card {
    const COPY: &str = "Copy a short text anywhere, then try again. Nothing was changed.";
    let card = match why {
        Refused::Denied => Card::new("macOS does not let Sneck read the clipboard")
            .text("Sneck has to keep what you had copied before the test uses the clipboard. So the test has not started, and nothing was changed.")
            .step("Open System Settings, Privacy & Security, Paste from Other Apps, and allow it for Sneck.")
            .step("Try again. If macOS asks whether Sneck may paste, allow it."),
        Refused::Unreadable => {
            Card::new("The clipboard holds something the app cannot put back").text(COPY)
        }
        Refused::TooLarge => Card::new("What you copied is too large to keep").text(COPY),
        Refused::Busy => Card::new("Another app is using the clipboard")
            .text("Wait a moment, then try again. Nothing was changed."),
        Refused::NoKeeper => Card::new("The clipboard could not be kept")
            .text("The part of the app that keeps it did not start. Try again. If it happens again, go on with the next test. Nothing was changed."),
    };
    card.button(Press::Again, "Try again")
        .button(Press::Next, "Next test")
}

pub fn giving_back() -> Card {
    Card::new("Putting back what you had copied").text("This takes a moment.")
}

/// Shown if the clipboard changed after an app should have copied something for the
/// test and did not do it in time.
pub fn whose_copy() -> Card {
    Card::new("Did you copy something yourself just now?")
        .text("The clipboard has changed, and the test cannot tell whether that was you or the test. With Yes it stays as it is. With No you get back what you had copied before the test.")
        .button(Press::Yes, "Yes")
        .button(Press::No, "No")
}

pub fn not_put_back() -> Card {
    Card::new("What you had copied is not back yet")
        .text("Another app may be using the clipboard. Sneck still has it. Try again, and close other apps if it goes on.")
        .text("If you give up, it is lost, and the test counts as not passed.")
        .button(Press::Again, "Try again")
        .button(Press::Next, "Give up")
}

/// Shown if the owner stops a paste test before any press of the hotkey was seen.
pub fn hotkey_did_nothing(system: System, spare: bool) -> Card {
    Card::new(format!(
        "Did you press {}, and nothing happened?",
        hotkey(system, spare)
    ))
    .text("With Yes the test has failed, because the hotkey did not reach Sneck. With No it counts as skipped.")
    .button(Press::Yes, "Yes")
    .button(Press::No, "No")
}

pub fn another_app(system: System, spare: bool) -> Card {
    Card::new("Did another app open too?")
        .text(format!(
            "The test did not pass. One reason could be another app that opens with {}, such as another launcher.",
            hotkey(system, spare)
        ))
        .button(Press::Yes, "Yes")
        .button(Press::No, "No")
}

pub fn clicking() -> Card {
    Card::new("Hands off the mouse, please")
        .text("The app is clicking below the see-through windows.")
}

pub fn seen_circles(screens: u32) -> Card {
    let title = match screens {
        1 => "Do you see a large circle on the screen?".to_owned(),
        _ => format!("Do you see a large circle on each of your {screens} screens?"),
    };
    Card::new(title)
        .text("It goes away when you answer.")
        .button(Press::Yes, "Yes")
        .button(Press::No, "No")
}

pub fn wait_for_notifications() -> Card {
    Card::new("Allow notifications").step("Choose Allow in the question that macOS shows.")
}

pub fn go_to_sleep(system: System) -> Card {
    let computer = computer(system);
    Card::new(format!("Put the {computer} to sleep now"))
        .step(match system {
            System::Macos => "Choose Sleep in the Apple menu.",
            _ => "Open the Start menu, choose Power, then Sleep.",
        })
        .step(match system {
            System::Windows => {
                "Wake the PC after 2 minutes and sign in. After more than 5 minutes Windows drops the notification.".to_owned()
            }
            _ => format!("Wake the {computer} after 2 minutes and sign in."),
        })
        .step("Look for a notification with the title Sneck test.")
        .button(Press::Stop, "Stop this test")
}

pub fn look_for_notification() -> Card {
    Card::new("Looking for the notification").text("Leave it where it is for a few seconds.")
}

pub fn seen_notification() -> Card {
    Card::new("How often did the notification appear?")
        .button(Press::Yes, "Once")
        .button(Press::More, "More than once")
        .button(Press::No, "Not at all")
}

/// The line that installs the second build.
pub fn update_line(system: System) -> &'static str {
    match system {
        System::Windows => {
            "powershell -ExecutionPolicy Bypass -File install-windows.ps1 -Version 0.0.2"
        }
        _ => "bash install-macos.sh --version 0.0.2",
    }
}

pub fn update(system: System) -> Card {
    let card = Card::new("Run the install script")
        .step("Open Terminal in the folder where you saved the script, usually your home folder.");
    match system {
        System::Windows => card.step("Paste this line and press Enter."),
        _ => card.step("Paste this line and press Return. If macOS asks to use your signing key, choose Always Allow."),
    }
    .step("The new build opens by itself. This window closes.")
    .exact(update_line(system))
    .button(Press::Stop, "Stop this test")
}

/// The only question after the update on Windows, where no permission can get lost.
pub fn updated_by_itself() -> Card {
    Card::new("Did the app close and open again by itself?")
        .text("Choose No if Windows showed a warning, or if you had to close or open anything yourself.")
        .button(Press::Yes, "Yes")
        .button(Press::No, "No")
}

pub fn seen_question() -> Card {
    Card::new("Did macOS ask you anything after the update?")
        .text("For example whether Sneck may use the keychain or control the computer. Questions during the installation do not count.")
        .button(Press::No, "No")
        .button(Press::Yes, "Yes")
}

/// Shown if the app saw no lock.
pub fn has_it_locked() -> Card {
    Card::new("Did the screen lock?")
        .text("The app tried three ways and saw no lock. Only you can tell whether there was one.")
        .button(Press::Yes, "Yes")
        .button(Press::No, "No")
}

/// Shown when a test did not pass, with what was measured.
pub fn problem(test: Test, outcome: &Outcome) -> Card {
    let (word, text, tone) = match outcome.verdict {
        Verdict::Fail => (
            "not passed",
            "This is a result too, so you can go on. Repeat it if you moved the mouse or pressed a key.",
            Tone::Danger,
        ),
        Verdict::NotRun => (
            "did not run",
            "Nothing was tested. You can repeat it or go on.",
            Tone::Warning,
        ),
        _ => (
            "not proved",
            "The test did not see enough to say whether it works. Repeat it if you can.",
            Tone::Warning,
        ),
    };
    let mut found = outcome.facts().join(", ");
    if let Some(first) = found.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    Card::new(format!("{}: {word}", test.name()))
        .text(text)
        .note(tone, found)
        .button(Press::Next, "Next test")
        .button(Press::Again, "Repeat")
}

pub fn finish(system: System, result: &str, open: usize, cleaned: Option<bool>) -> Card {
    let card = Card::new("Copy the result into the chat")
        .text("It holds numbers, pass or fail for each try and system versions. It is also in the file sneck-visit.txt in your home folder.")
        .exact(result);
    let card = match open {
        0 => card,
        1 => card.text("One test has not run. Choose it in the list if you still want to run it."),
        _ => card.text(format!(
            "{open} tests have not run. Choose one in the list if you still want to run it."
        )),
    };
    match cleaned {
        None => card
            .text(match system {
                System::Macos => "Afterwards, clean up. That removes the test key, the notification and the saved state, but keeps the result file.",
                _ => "Afterwards, clean up. That removes the notification and the saved state, but keeps the result file.",
            })
            .button(Press::CleanUp, "Clean up"),
        Some(true) => card.note(
            Tone::Success,
            "Cleaned up. You can close the app. When you install Sneck later, it replaces this test app.",
        ),
        Some(false) => card
            .note(Tone::Warning, "Something could not be removed. Try once more.")
            .button(Press::CleanUp, "Clean up"),
    }
}

/// Every card of a system, to look at them without running the tests.
pub fn all(system: System) -> Vec<Card> {
    let mut cards: Vec<_> = system
        .tests()
        .iter()
        .map(|test| intro(system, *test, false))
        .collect();
    let failed = Outcome::passed_if(false)
        .with("pasted", 12_u32)
        .with("stopped", "paste did not arrive");
    let not_proved = Outcome::not_proved("awake when it came due").with("seen", "once");
    cards.push(intro(system, Test::Update, true));
    if system == System::Macos {
        cards.extend([
            wait_for_accessibility(),
            wait_for_finder(),
            wait_for_notifications(),
            clipboard_not_kept(Refused::Denied),
            seen_question(),
            has_it_locked(),
        ]);
    }
    if system == System::Windows {
        cards.push(updated_by_itself());
    }
    for test in [
        Test::Browser,
        Test::FullScreen,
        Test::Terminal,
        Test::Electron,
    ] {
        cards.push(bring_up(system, test, false, None));
    }
    for miss in Miss::ALL {
        let problem = missed(system, miss, true);
        cards.push(bring_up(system, Test::Electron, true, Some(&problem)));
    }
    for why in [
        Refused::Unreadable,
        Refused::TooLarge,
        Refused::Busy,
        Refused::NoKeeper,
    ] {
        cards.push(clipboard_not_kept(why));
    }
    let result = "Sneck visit, build 0.0.2\nsystem 26.5.1, build 25F80, screens 2\nPaste, browser: try 2 of 2, pass. sent 50 of 50, pasted 50 of 50, missing 0, repeated 0\n  try 1, FAIL. sent 12 of 50, pasted 11 of 50, missing 1, stopped paste did not arrive";
    cards.extend([
        keeping(system),
        working(Test::Programs),
        pasting(system, false, 18, ROUNDS),
        giving_back(),
        whose_copy(),
        not_put_back(),
        hotkey_did_nothing(system, false),
        another_app(system, false),
        clicking(),
        seen_circles(1),
        seen_circles(2),
        go_to_sleep(system),
        look_for_notification(),
        seen_notification(),
        update(system),
        problem(Test::Terminal, &failed),
        problem(Test::Reminder, &not_proved),
        problem(Test::Overlay, &Outcome::stopped("the windows did not open")),
        finish(system, result, 2, None),
        finish(system, result, 0, Some(true)),
        finish(system, result, 1, Some(false)),
    ]);
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything a person reads on a card.
    fn words(card: &Card) -> Vec<&str> {
        let mut words = vec![card.title.as_str()];
        words.extend(card.text.iter().chain(&card.steps).map(String::as_str));
        words.extend(card.changes.as_deref());
        words.extend(card.note.as_ref().map(|note| note.text.as_str()));
        words.extend(card.buttons.iter().map(|button| button.label.as_str()));
        words
    }

    #[test]
    fn the_words_keep_to_the_rules_for_text() {
        for system in [System::Macos, System::Windows, System::Other] {
            for card in all(system) {
                for text in words(&card) {
                    assert!(!text.is_empty() && !text.contains([';', '!']), "{text}");
                }
            }
        }
    }

    #[test]
    fn the_page_in_full_screen_says_how_to_get_back() {
        for (system, keys) in [
            (System::Macos, "Control+Command+F"),
            (System::Windows, "F11"),
        ] {
            let over = over(system, Test::FullScreen);
            let way_back = format!("Leave full screen with {keys} and go back to Sneck");
            assert_eq!(over, format!("The test is over. {way_back}"));
            for card in [
                intro(system, Test::FullScreen, false),
                bring_up(system, Test::FullScreen, false, None),
            ] {
                assert!(card.text.iter().any(|text| text.contains(&way_back)));
            }
        }
    }

    #[test]
    fn the_owner_hears_about_the_word_that_the_test_left_in_a_document() {
        for miss in Miss::ALL {
            let mentions = |pasted| {
                let text = missed(System::HERE, miss, pasted);
                text.matches("sneck-").count()
            };
            assert_eq!(mentions(true), 1, "{miss:?}");
            let by_itself = usize::from(miss == Miss::NotCopied);
            assert_eq!(mentions(false), by_itself, "{miss:?}");
        }
    }

    #[test]
    fn each_system_gets_its_own_line_for_the_update() {
        for (system, script) in [
            (System::Macos, "install-macos.sh"),
            (System::Windows, "install-windows.ps1"),
        ] {
            assert!(system.tests().contains(&Test::Update));
            let line = update(system).exact.unwrap();
            assert!(line.contains(script) && line.ends_with("0.0.2"), "{line}");
        }
    }

    #[test]
    fn a_result_that_proves_nothing_does_not_look_like_a_failure() {
        let card = problem(
            Test::Reminder,
            &Outcome::not_proved("awake when it came due"),
        );
        assert_eq!(card.title, "Notification, short sleep: not proved");
        let note = card.note.unwrap();
        assert_eq!(note.tone, Tone::Warning);
        assert_eq!(note.text, "Because awake when it came due");
        let card = problem(
            Test::Reminder,
            &Outcome::passed_if(false).with("seen", "never"),
        );
        assert_eq!(card.note.unwrap().tone, Tone::Danger);
    }

    #[test]
    fn every_test_can_be_skipped_and_says_what_it_changes() {
        for system in [System::Macos, System::Windows, System::Other] {
            for test in system.tests() {
                let card = intro(system, *test, false);
                let presses: Vec<_> = card.buttons.iter().map(|button| button.press).collect();
                assert_eq!(presses, [Press::Start, Press::Skip]);
                assert!(card.changes.is_some(), "{test:?}");
            }
        }
    }

    #[test]
    fn a_pc_is_never_told_about_a_mac() {
        for card in all(System::Windows) {
            for text in words(&card) {
                for word in ["macOS", "Mac ", "Option+", "Command", "Finder", "test key"] {
                    assert!(!text.contains(word), "{text}");
                }
            }
        }
    }
}
