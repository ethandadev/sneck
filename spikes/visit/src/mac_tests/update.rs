//! Whether permissions and a saved key survive an update. Build A gets them, and
//! build B, installed by the install script, looks without asking.

use std::thread::sleep;
use std::time::Duration;

use crate::cards;
use crate::desk::Desk;
use crate::guide::Press;
use crate::native::{permissions, system, test_key};
use crate::outcome::{Outcome, Verdict};
use crate::saved::Granted;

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
    let automation = permissions::finder(true);
    let key: [u8; 32] = desk.random();
    let saved = test_key::save(&key) && test_key::read_quietly().is_ok_and(|read| read == key);
    desk.saved.granted = Some(Granted {
        build: desk.build(),
        accessibility: true,
        automation,
        key: saved.then(|| key.to_vec()),
    });
    Outcome::passed_if(automation && saved)
        .with("accessibility", true)
        .with("automation", automation)
        .with("test key", saved)
}

pub fn run(desk: &mut Desk, updated: bool) -> Outcome {
    if desk.saved.granted.is_none() {
        return Outcome::stopped("permissions were skipped");
    }
    if updated {
        return look(desk);
    }
    // The install script closes this app, and the new build goes on from the
    // saved state. So the only way back here is the button.
    desk.ask_button(&cards::update());
    Outcome::new(Verdict::Skipped)
}

fn look(desk: &Desk) -> Outcome {
    let Some(before) = &desk.saved.granted else {
        return Outcome::stopped("permissions were skipped");
    };
    let accessibility = permissions::accessibility();
    let automation = permissions::finder(false);
    let read = test_key::read_quietly();
    let key = read
        .as_ref()
        .is_ok_and(|key| Some(key) == before.key.as_ref());
    let asked = desk.ask_button(&cards::seen_question()) == Press::Yes;
    let kept = accessibility == before.accessibility
        && automation == before.automation
        && key == before.key.is_some();
    let outcome = Outcome::passed_if(kept && !asked)
        .with("accessibility kept", accessibility)
        .with("automation kept", automation)
        .with("test key readable", key)
        .with("macOS asked again", asked);
    match read {
        Err(error) => outcome.with("test key error", i64::from(error)),
        Ok(_) => outcome,
    }
}
