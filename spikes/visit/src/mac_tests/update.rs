//! Whether permissions and a saved key survive an update. Build A gets them, and
//! build B, installed by the install script, looks without asking the owner.

use std::thread::sleep;
use std::time::Duration;

use objc2_core_services::{errAEEventNotPermitted, errAEEventWouldRequireUserConsent};

use crate::cards;
use crate::desk::Desk;
use crate::guide::Press;
use crate::native::{finder, permissions, system, test_key};
use crate::outcome::{Outcome, Verdict};
use crate::saved::Granted;
use crate::update::{self, NOT_PERMITTED, Parts, WOULD_ASK, given, judge};

// `update.rs` is tested on Linux too, where Apple's names are missing.
const _: () = assert!(NOT_PERMITTED == errAEEventNotPermitted);
const _: () = assert!(WOULD_ASK == errAEEventWouldRequireUserConsent);

pub fn give(desk: &mut Desk) -> Outcome {
    if !permissions::accessibility() {
        permissions::ask_for_accessibility();
        desk.forget_answers();
        desk.show(cards::wait_for_accessibility());
        while !permissions::accessibility() {
            match desk.pressed() {
                Some(Press::OpenSettings) => {
                    desk.on_main(|| system::open(permissions::ACCESSIBILITY_SETTINGS));
                }
                Some(Press::Skip) => return Outcome::new(Verdict::Skipped),
                _ => sleep(Duration::from_millis(300)),
            }
        }
        desk.show_guide();
    }

    desk.show(cards::wait_for_finder());
    let automation = automation(desk, true);
    let key: [u8; 32] = desk.random();
    let saved = test_key::save(&key) && test_key::read_quietly().is_ok_and(|read| read == key);
    desk.saved.granted = Some(Granted {
        build: desk.build(),
        accessibility: true,
        automation,
        key: saved.then(|| key.to_vec()),
    });
    given(automation, saved)
}

/// Whether Sneck may ask Finder something. With `ask`, macOS may ask the owner first.
fn automation(desk: &Desk, ask: bool) -> Option<bool> {
    update::automation(permissions::finder(ask), || desk.on_main(finder::answers))
}

/// What the new build finds. Nothing here makes macOS ask.
pub fn look(desk: &Desk) -> Outcome {
    let Some(before) = &desk.saved.granted else {
        return Outcome::stopped("permissions were skipped");
    };
    if before.build == desk.build() {
        return Outcome::stopped("permissions were given to this build");
    }
    let read = test_key::read_quietly();
    let now = Parts {
        accessibility: permissions::accessibility(),
        automation: automation(desk, false),
        key: read
            .as_ref()
            .is_ok_and(|key| Some(key) == before.key.as_ref()),
    };
    let had = Parts {
        accessibility: before.accessibility,
        automation: before.automation,
        key: before.key.is_some(),
    };
    let asked = desk.ask_button(cards::seen_question()) == Press::Yes;
    let outcome = judge(had, now, asked);
    match read {
        Err(error) if had.key => outcome.with("test key error", i64::from(error)),
        _ => outcome,
    }
}
