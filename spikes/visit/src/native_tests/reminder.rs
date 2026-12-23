//! Whether a notification that comes due during sleep appears once after waking.

use std::thread::sleep;
use std::time::{Duration, SystemTime};

use crate::cards;
use crate::desk::Desk;
use crate::guide::Press;
use crate::native::{reminder, system};
use crate::outcome::{Outcome, Verdict};
use crate::plan::System;

const AFTER: Duration = Duration::from_secs(60);
/// How long after waking the notification may still take.
const LATE: Duration = Duration::from_secs(15);

pub fn run(desk: &Desk) -> Outcome {
    if System::HERE == System::Macos {
        desk.show(cards::wait_for_notifications());
    }
    if !reminder::ask() {
        return Outcome::stopped("notifications are off");
    }
    reminder::remove();
    let (began, awake_before) = (SystemTime::now(), system::awake());
    if !reminder::schedule("Sneck test", "You can close this.", AFTER) {
        return Outcome::stopped("not accepted by the system");
    }

    // The clock on the wall goes on during sleep, and the other one does not.
    let asleep = || {
        let passed = began.elapsed().unwrap_or_default();
        passed.saturating_sub(system::awake().saturating_sub(awake_before))
    };
    desk.forget_answers();
    desk.show(cards::go_to_sleep(System::HERE));
    while began.elapsed().unwrap_or_default() < AFTER + LATE {
        if desk.pressed() == Some(Press::Stop) {
            reminder::remove();
            return Outcome::new(Verdict::Skipped);
        }
        sleep(Duration::from_millis(500));
    }
    let slept = asleep();
    desk.show(cards::look_for_notification());
    // Right after waking, the time is up at once, so it gets a little longer.
    sleep(LATE);
    let listed = reminder::shown();
    let seen = desk.ask_button(cards::seen_notification());
    reminder::remove();

    let slept = i64::try_from(slept.as_secs()).unwrap_or(i64::MAX);
    // If the computer was awake when it came due, this proves nothing about sleep.
    let outcome = if slept < 30 {
        Outcome::stopped("the computer did not sleep")
    } else {
        Outcome::passed_if(seen == Press::Yes)
    };
    let outcome = outcome.with("asleep seconds", slept).with(
        "seen",
        match seen {
            Press::Yes => "once",
            Press::More => "more than once",
            _ => "never",
        },
    );
    match listed {
        Some(listed) => outcome.with("listed", listed),
        None => outcome,
    }
}
