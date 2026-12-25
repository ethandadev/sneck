//! An operation of risk `read` that changes something never gets to do it. It is
//! told `Blocked`, so the test that every ready operation has cannot pass.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context as TaskContext, Poll, Waker};
use std::time::Duration;

use sneck_contracts::action::{
    ActionSpec, Context, Handler, Input, Operation, Outcome, ResolvedCall, Risk, Services, Target,
    TargetKind, UncheckedCall,
};
use sneck_contracts::approval::Press;
use sneck_contracts::capability::{Later, Lock, Platform};
use sneck_contracts::clock::{Clock, Moment};
use sneck_contracts::problem::Problem;
use sneck_contracts::random::{Chance, RandomError, SecureRandom};
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;
use sneck_contracts::value::Timestamp;

use crate::rules::Registry;

/// Counts how often it was locked. Nothing else about it works.
#[derive(Default)]
struct Computer {
    locked: AtomicU32,
}

impl Lock for Computer {
    fn lock(&self) -> Later<'_, ()> {
        self.locked.fetch_add(1, Ordering::Relaxed);
        Box::pin(std::future::ready(Ok(())))
    }
}

impl Platform for Computer {
    fn system(&self) -> System {
        System::Macos
    }

    fn version(&self) -> (u32, u32) {
        (26, 5)
    }

    fn lock(&self) -> &dyn Lock {
        self
    }
}

impl Clock for Computer {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }

    fn elapsed(&self) -> Duration {
        Duration::ZERO
    }

    fn boot(&self) -> String {
        String::new()
    }

    fn time_zone(&self) -> String {
        "UTC".to_owned()
    }

    fn wait(&self, _time: Duration) -> BoxFuture<'_, ()> {
        Box::pin(std::future::ready(()))
    }
}

impl Chance for Computer {
    fn pick(&self, _count: NonZeroU32) -> u32 {
        0
    }
}

impl SecureRandom for Computer {
    fn fill(&self, _bytes: &mut [u8]) -> Result<(), RandomError> {
        Err(RandomError)
    }
}

impl Services for Computer {
    fn platform(&self) -> &dyn Platform {
        self
    }

    fn clock(&self) -> &dyn Clock {
        self
    }

    fn chance(&self) -> &dyn Chance {
        self
    }

    fn secure_random(&self) -> &dyn SecureRandom {
        self
    }
}

fn this_computer() -> Target {
    Target::new(TargetKind::Computer, "this", "This computer")
}

struct LockTheScreen;

impl Handler for LockTheScreen {
    fn prepare<'a>(
        &'a self,
        input: Input,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<ResolvedCall, Problem>> {
        let mut call = context.call(input).does("Locks the screen");
        call.targets = vec![this_computer()];
        Box::pin(std::future::ready(Ok(call)))
    }

    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            call.recheck(&[this_computer()])?;
            context.platform().lock().lock().await?;
            Ok(Outcome::message("Locked"))
        })
    }
}

/// Nothing here waits for real, so asking again at once is fine.
fn wait_for<T>(mut future: BoxFuture<'_, T>) -> T {
    let mut task = TaskContext::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut task) {
            return value;
        }
    }
}

/// Presses Enter on the first operation of an action.
fn run(spec: &ActionSpec, handler: &dyn Handler, computer: &Computer) -> Result<Outcome, Problem> {
    let operation = Operation::of(spec, &spec.operations[0].id).unwrap();
    let context = Context::new(&operation, computer);
    let call = wait_for(handler.prepare(Input::default(), &context))?;
    let call = operation.check(context.caller(), context.trigger(), call);
    let now = Moment {
        now: Timestamp(0),
        elapsed: Duration::ZERO,
    };
    let call = UncheckedCall::by_person(call.unwrap(), Press::new(now), None).unwrap();
    let context = context.to_execute(&call);
    wait_for(handler.execute(call, &context))
}

#[test]
fn a_read_that_changes_something_is_stopped() {
    let mut registry = Registry::real();
    let spec = registry.action(27);
    let computer = Computer::default();
    run(spec, &LockTheScreen, &computer).unwrap();
    assert_eq!(computer.locked.load(Ordering::Relaxed), 1);

    spec.operations[0].risk = Risk::Read;
    let outcome = run(spec, &LockTheScreen, &computer);
    assert!(
        matches!(outcome, Err(Problem::Blocked { .. })),
        "{outcome:?}"
    );
    assert_eq!(computer.locked.load(Ordering::Relaxed), 1);
}
