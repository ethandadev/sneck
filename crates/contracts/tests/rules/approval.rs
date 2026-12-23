use std::time::Duration;

use sneck_contracts::action::{
    Caller, Reach, ResolvedCall, Risk, Target, TargetKind, UncheckedCall,
};
use sneck_contracts::approval::{
    Approval, ApprovalChoice, ApprovalError, ApprovalQuestion, CARD_DEAF, HOLD, LIFETIME,
    PendingApproval, Press, Step,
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

/// So long after the call was shown, one second after it was resolved.
fn shown_for(time: Duration) -> Moment {
    Moment {
        elapsed: after(1).elapsed + time,
        ..after(1)
    }
}

fn tap(moment: Moment) -> Press {
    Press::new(moment)
}

fn hold(began: Moment, time: Duration) -> Press {
    Press::new(began).released(Moment {
        elapsed: began.elapsed + time,
        ..began
    })
}

fn pending(call: ResolvedCall) -> PendingApproval {
    let question = ApprovalQuestion {
        asked: "Move them".to_owned(),
        model: "Claude".to_owned(),
        earlier: Vec::new(),
        step: 1,
        title: "Move things".to_owned(),
        call,
        result_goes_to: None,
        choices: vec![ApprovalChoice::RunAndShow, ApprovalChoice::Skip],
    };
    PendingApproval::new(ApprovalId::fixed("card"), question, step("one"), after(0))
}

fn approval() -> Approval {
    let mut card = pending(call());
    card.shown(after(1));
    card.answer(ApprovalChoice::RunAndShow, tap(after(2)))
        .unwrap()
}

#[test]
fn the_card_follows_from_the_call() {
    let pending = pending(call());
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

fn destroys() -> ResolvedCall {
    ResolvedCall {
        risk: Risk::Destroy,
        ..call()
    }
}

const TICK: Duration = Duration::from_millis(1);

/// Whoever types while the card appears has not read it, so no answer counts
/// that began before it or in its first moment. The card goes on waiting.
#[test]
fn a_card_takes_no_answer_that_began_before_it_was_read() {
    for choice in [ApprovalChoice::RunAndShow, ApprovalChoice::Skip] {
        let answer = |card: &mut PendingApproval, press| card.answer(choice, press).unwrap_err();
        let mut card = pending(call());
        for never_shown in [after(0), after(100)] {
            let refused = answer(&mut card, tap(never_shown));
            assert_eq!(refused, ApprovalError::TooEarly);
        }
        card.shown(after(1));
        for early in [
            after(0),
            after(1),
            shown_for(CARD_DEAF - TICK),
            shown_for(CARD_DEAF),
        ] {
            let refused = answer(&mut card, tap(early));
            assert_eq!(refused, ApprovalError::TooEarly);
            let refused = answer(&mut card, hold(early, 10 * HOLD));
            assert_eq!(refused, ApprovalError::TooEarly);
        }
        // It was covered and is there again.
        card.shown(after(60));
        let refused = answer(&mut card, tap(after(59)));
        assert_eq!(refused, ApprovalError::TooEarly);

        let answered = card.answer(choice, tap(after(61)));
        assert_eq!(answered.is_ok(), choice == ApprovalChoice::RunAndShow);
        let again = answer(&mut card, tap(after(62)));
        assert_eq!(again, ApprovalError::Missing);
    }

    let mut card = pending(destroys());
    card.shown(after(1));
    let early = hold(shown_for(CARD_DEAF - TICK), 10 * HOLD);
    let refused = card.answer(ApprovalChoice::RunAndShow, early);
    assert_eq!(refused.unwrap_err(), ApprovalError::TooEarly);
    let read = hold(shown_for(CARD_DEAF + TICK), HOLD);
    assert!(card.answer(ApprovalChoice::RunAndShow, read).is_ok());
}

/// The same for what the person started. There the key that prepared the call is
/// often still down when the call appears.
#[test]
fn a_press_answers_only_what_was_already_shown() {
    let start = |call, press, shown| {
        UncheckedCall::by_person(call, &Caller::Person, press, shown).map(drop)
    };
    let asks = || call().confirm("Really?");
    let shown = Some(after(1));
    for wants_more in [asks(), destroys()] {
        let refused = start(wants_more.clone(), hold(after(2), HOLD), None);
        assert_eq!(refused, Err(ApprovalError::Missing));
        for early in [after(0), after(1)] {
            let refused = start(wants_more.clone(), hold(early, 10 * HOLD), shown);
            assert_eq!(refused, Err(ApprovalError::TooEarly));
        }
        let answer = hold(shown_for(TICK), HOLD);
        assert_eq!(start(wants_more, answer, shown), Ok(()));
    }
    assert_eq!(start(asks(), tap(shown_for(TICK)), shown), Ok(()));
    let asks_nothing = ResolvedCall {
        confirm: None,
        ..call()
    };
    assert_eq!(start(asks_nothing, tap(after(0)), None), Ok(()));
}

#[test]
fn a_hold_needs_its_whole_time() {
    let start = |press| {
        let shown = Some(after(1));
        UncheckedCall::by_person(destroys(), &Caller::Person, press, shown).map(drop)
    };
    let too_short = Err(ApprovalError::HeldTooShort);
    assert_eq!(start(hold(after(2), HOLD)), Ok(()));
    assert_eq!(start(hold(after(2), HOLD - TICK)), too_short);
    assert_eq!(start(tap(after(2))), too_short);
    let backwards = tap(after(4)).released(after(2));
    assert_eq!(start(backwards), too_short);
    // The key came up, and the bar in the window went on filling.
    let let_go = hold(after(2), HOLD - TICK);
    assert_eq!(start(let_go.released(after(60))), too_short);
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
    const { assert!(!Copies::<UncheckedCall>::ANSWER) };
    // `answer` and `by_person` take it, so one hold cannot start two things.
    const { assert!(!Copies::<Press>::ANSWER) };
    const { assert!(Copies::<Step>::ANSWER) };
}
