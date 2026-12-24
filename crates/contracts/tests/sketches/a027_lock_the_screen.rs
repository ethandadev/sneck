//! Changes something and says so only after looking.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use sneck_contracts::action::{
    ActionHandlers, Context, Handler, Input, Outcome, ResolvedCall, Target, TargetKind,
    UncheckedCall,
};
use sneck_contracts::capability::{CapabilityError, Later, Lock, LockState};
use sneck_contracts::problem::Problem;
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;

use crate::harness::{Bench, Fake, entry};

const CATALOG: &str = r#"
number = 27
id = "lock-the-screen"
title = "Lock the screen"
does = "Locks right away and checks that it worked"
enter = "Lock"
icon = "lock-keyhole"
keywords = ["lock", "away"]
kind = "useful"
group = "system"
view = "none"
reach = "computer"
platforms = ["macos", "windows"]

[[operations]]
id = "lock"
risk = "change"
ai = "offered"
ai_description = "Locks the screen of this computer."
timeout_ms = 5000
state = "ready"
launcher = "hides-first"
"#;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("lock-the-screen").on("lock", LockScreen)
}

struct LockScreen;

fn this_computer() -> Target {
    Target::new(TargetKind::Computer, "this", "This computer")
}

impl Handler for LockScreen {
    fn prepare<'a>(
        &'a self,
        input: Input,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<ResolvedCall, Problem>> {
        let call = context.call(input).does("Locks the screen");
        Box::pin(async move { Ok(call.target(this_computer())) })
    }

    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            call.recheck(&[this_computer()])?;
            let keys = match context.platform().system() {
                System::Macos => "Control-Command-Q",
                System::Windows => "Windows+L",
            };
            let failed = || Problem::failed(format!("Could not lock the screen. Press {keys}."));
            let lock = context.platform().lock();
            lock.lock().await.map_err(|_| failed())?;
            for _ in 0..30 {
                match lock.state().await? {
                    LockState::Locked => return Ok(Outcome::message("Locked")),
                    LockState::Unlocked => {}
                    LockState::Unknown => {
                        return Err(Problem::Failed {
                            message: "Could not confirm that the screen locked".to_owned(),
                            may_have_happened: true,
                        });
                    }
                }
                context.clock().wait(Duration::from_millis(100)).await;
            }
            Err(failed())
        })
    }
}

#[test]
fn a_missing_system_call_names_the_keys() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "lock");
    for (system, sentence) in [
        (
            System::Macos,
            "Could not lock the screen. Press Control-Command-Q.",
        ),
        (
            System::Windows,
            "Could not lock the screen. Press Windows+L.",
        ),
    ] {
        let fake = Fake::on(system);
        let outcome = bench.run(Input::default(), &bench.context(&fake));
        assert_eq!(outcome, Err(Problem::failed(sentence)));
    }
}

/// Answers `Unlocked` this many times and then `Locked`.
struct SlowLock {
    calls: &'static AtomicU32,
    unlocked: AtomicU32,
}

impl Lock for SlowLock {
    fn lock(&self) -> Later<'_, ()> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Box::pin(std::future::ready(Ok(())))
    }

    fn state(&self) -> Later<'_, LockState> {
        let left = self
            .unlocked
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                Some(left.saturating_sub(1))
            });
        let state = match left {
            Ok(0) => LockState::Locked,
            _ => LockState::Unlocked,
        };
        Box::pin(std::future::ready(Ok::<_, CapabilityError>(state)))
    }
}

#[test]
fn a_slow_lock_is_called_once_and_waited_for() {
    static CALLS: AtomicU32 = AtomicU32::new(0);
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "lock");
    let mut fake = Fake::on(System::Macos);
    fake.lock = Box::new(SlowLock {
        calls: &CALLS,
        unlocked: AtomicU32::new(10),
    });
    let outcome = bench.run(Input::default(), &bench.context(&fake));
    assert_eq!(outcome, Ok(Outcome::message("Locked")));
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);
}
