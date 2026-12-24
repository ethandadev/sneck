//! Whether a notification that comes due during a short sleep appears once after
//! waking. What counts as asleep is in `sleep.rs`.

use std::thread::sleep;
use std::time::{Duration, SystemTime};

use crate::cards;
use crate::desk::Desk;
use crate::guide::Press;
use crate::native::{reminder, system};
use crate::outcome::{Outcome, Verdict};
use crate::plan::System;
use crate::sleep::{Allowed, Seen, Watch};

const AFTER: Duration = Duration::from_secs(60);
/// How long after waking the notification may still take.
const LATE: Duration = Duration::from_secs(15);

pub fn run(desk: &Desk) -> Outcome {
    #[cfg(target_os = "macos")]
    desk.show(cards::wait_for_notifications());
    #[cfg(windows)]
    desk.show(cards::working(crate::plan::Test::Reminder));
    match prepare() {
        Ok(facts) => watch(desk).and(facts),
        Err(stopped) => stopped,
    }
}

/// What macOS says about notifications of Sneck, or the result if there can be none.
#[cfg(target_os = "macos")]
pub fn prepare() -> Result<Outcome, Outcome> {
    match reminder::ask() {
        Allowed::Yes => Ok(Outcome::new(Verdict::Info)),
        Allowed::No => Err(Outcome::stopped("notifications are off")),
        Allowed::Unknown(why) => {
            Err(Outcome::stopped("macOS did not allow notifications").with("answer", why))
        }
    }
}

/// What Windows says about notifications of Sneck before and after the first one, or
/// the result if there can be none. Only a clear no ends the test, because Windows
/// may not know the program before its first notification.
#[cfg(windows)]
pub fn prepare() -> Result<Outcome, Outcome> {
    let before = reminder::setting();
    let off = |setting: &Allowed| *setting == Allowed::No;
    let mut facts = Outcome::new(Verdict::Info);
    if off(&before) {
        return Err(Outcome::stopped("notifications are off"));
    }
    facts = facts.with("setting before the first one", before.value());
    if let Err(error) = reminder::show_first() {
        facts = facts.with("first one not shown", error);
    }
    let after = reminder::setting();
    let is_off = off(&after);
    facts = facts.with("setting after it", after.value());
    if is_off {
        Err(Outcome::stopped("notifications are off").and(facts))
    } else {
        Ok(facts)
    }
}

fn watch(desk: &Desk) -> Outcome {
    reminder::remove();
    let (began, awake_before) = (SystemTime::now(), system::awake());
    if let Err(why) = reminder::schedule("Sneck test", "You can close this.", AFTER) {
        return Outcome::stopped("not accepted by the system").with("answer", why);
    }

    // The clock on the wall goes on during sleep, and the other one does not.
    let passed = || began.elapsed().unwrap_or_default();
    let mut watch = Watch::new(AFTER);
    desk.forget_answers();
    desk.show(cards::go_to_sleep(System::HERE));
    while passed() < AFTER + LATE {
        if desk.pressed() == Some(Press::Stop) {
            reminder::remove();
            return Outcome::new(Verdict::Skipped);
        }
        sleep(Duration::from_millis(500));
        watch.look(passed());
    }
    let asleep = passed().saturating_sub(system::awake().saturating_sub(awake_before));
    desk.show(cards::look_for_notification());
    // Right after waking, the time is up at once, so it gets a little longer.
    sleep(LATE);
    let listed = reminder::shown();
    let seen = match desk.ask_button(cards::seen_notification()) {
        Press::Yes => Seen::Once,
        Press::More => Seen::More,
        _ => Seen::Never,
    };
    reminder::remove();
    let outcome = watch.outcome(System::HERE, seen, asleep);
    match listed {
        Some(listed) => outcome.with("listed", listed),
        None => outcome,
    }
}
