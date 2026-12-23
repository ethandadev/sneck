use std::time::Duration;

use sneck_contracts::action::{Reach, Target, TargetKind};
use sneck_contracts::approval::{
    Approval, ApprovalChoice, ApprovalError, ApprovalQuestion, HOLD, Hold, LIFETIME,
    PendingApproval, Step,
};
use sneck_contracts::clock::Moment;
use sneck_contracts::names::{ApprovalId, CallHash, ConversationId, ToolCallId};
use sneck_contracts::problem::Problem;
use sneck_contracts::value::Timestamp;

use crate::canonical::call;

fn step(tool_call: &'static str) -> Step {
    Step {
        conversation: ConversationId::fixed("chat"),
        tool_call: ToolCallId::fixed(tool_call),
    }
}

/// So many seconds after the call was resolved.
fn after(seconds: u64) -> Moment {
    Moment {
        now: Timestamp(1_000_000 + seconds as i64 * 1000),
        elapsed: Duration::from_secs(50 + seconds),
    }
}

fn pending() -> PendingApproval {
    let question = ApprovalQuestion {
        asked: "Move them".to_owned(),
        model: "Claude".to_owned(),
        earlier: Vec::new(),
        step: 1,
        title: "Move things".to_owned(),
        call: call(),
        result_goes_to: None,
        choices: vec![ApprovalChoice::RunAndShow, ApprovalChoice::Skip],
    };
    PendingApproval::new(ApprovalId::fixed("card"), question, step("one"), after(0))
}

fn approval() -> Approval {
    pending().answer(ApprovalChoice::RunAndShow, None).unwrap()
}

#[test]
fn the_card_follows_from_the_call() {
    let pending = pending();
    let card = pending.card();
    assert_eq!(card.number, CallHash::of(&call()).request_number());
    assert_eq!(card.reach, Reach::Outside);
    let lifetime = LIFETIME.as_millis() as i64;
    assert_eq!(card.expires_at, Timestamp(after(0).now.0 + lifetime));
}

#[test]
fn it_opens_exactly_the_call_that_was_shown() {
    let granted = approval().redeem(call(), &step("one"), after(299)).unwrap();
    let call_again = granted.call.recheck(&call().targets).unwrap();
    assert_eq!(call_again, call());
}

#[test]
fn another_call_is_refused() {
    let mut other = call();
    other.targets[0]
        .facts
        .insert("bytes".to_owned(), 641_u32.into());
    let refused = approval().redeem(other, &step("one"), after(1));
    assert_eq!(refused.unwrap_err(), ApprovalError::OtherCall);
}

#[test]
fn another_step_or_another_chat_is_refused() {
    let refused = approval().redeem(call(), &step("two"), after(1));
    assert_eq!(refused.unwrap_err(), ApprovalError::OtherStep);
    let elsewhere = Step {
        conversation: ConversationId::fixed("other"),
        ..step("one")
    };
    let refused = approval().redeem(call(), &elsewhere, after(1));
    assert_eq!(refused.unwrap_err(), ApprovalError::OtherStep);
}

#[test]
fn it_expires_after_five_minutes() {
    let refused = approval().redeem(call(), &step("one"), after(300));
    assert_eq!(refused.unwrap_err(), ApprovalError::Expired);
}

#[test]
fn a_target_that_changed_after_the_approval_stops_the_call() {
    let granted = approval().redeem(call(), &step("one"), after(1)).unwrap();
    let mut now = call().targets;
    now[1] = Target::new(TargetKind::File, "/tmp/c", "c");
    let Err(Problem::Changed { changes }) = granted.call.recheck(&now) else {
        panic!("it ran");
    };
    assert_eq!(changes.len(), 2, "one is gone and one is new");
}

#[test]
fn a_hold_needs_its_whole_time() {
    let at = |elapsed| Moment {
        now: Timestamp(0),
        elapsed,
    };
    let pressed = Duration::from_secs(1);
    let hold = |released| Hold {
        pressed: at(pressed),
        released: at(released),
    };
    assert!(hold(pressed + HOLD).is_complete());
    assert!(!hold(pressed + HOLD - Duration::from_millis(1)).is_complete());
    assert!(!hold(Duration::ZERO).is_complete());
}

#[test]
fn an_approval_cannot_be_copied_or_written_down() {
    trait Answers {
        const ANSWER: bool = false;
    }
    struct Copies<T>(std::marker::PhantomData<T>);
    impl<T> Answers for Copies<T> {}
    #[allow(dead_code, reason = "it is only chosen if the type can be copied")]
    impl<T: Clone> Copies<T> {
        const ANSWER: bool = true;
    }
    struct Writes<T>(std::marker::PhantomData<T>);
    impl<T> Answers for Writes<T> {}
    #[allow(dead_code, reason = "it is only chosen if the type can be written")]
    impl<T: serde::Serialize> Writes<T> {
        const ANSWER: bool = true;
    }
    const { assert!(!Copies::<Approval>::ANSWER) };
    const { assert!(!Writes::<Approval>::ANSWER) };
    const { assert!(!Copies::<PendingApproval>::ANSWER) };
    const { assert!(!Copies::<sneck_contracts::action::UncheckedCall>::ANSWER) };
    const { assert!(Copies::<Step>::ANSWER) };
}
