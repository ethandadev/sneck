use std::time::Duration;

use sneck_contracts::action::{
    ActionSpec, Caller, CheckedCall, Operation, Reach, ResolvedCall, Risk, Target, TargetKind,
    Trigger, UncheckedCall,
};
use sneck_contracts::approval::{
    Answered, Approval, ApprovalChoice, ApprovalError, ApprovalQuestion, CARD_DEAF, HOLD, LIFETIME,
    PendingApproval, Press,
};
use sneck_contracts::clock::Moment;
use sneck_contracts::names::{ApprovalId, CallHash, ConversationId, OperationId, ToolCallId};
use sneck_contracts::problem::Problem;
use sneck_contracts::value::Timestamp;

use crate::canonical;

const ENTRY: &str = r#"
number = 5
id = "move-things"
title = "Move things"
does = "Moves things"
enter = "Move"
icon = "folder-input"
kind = "useful"
group = "files"
view = "form"
reach = "outside"
platforms = ["macos", "windows"]

[[operations]]
id = "move"
risk = "change"
reads = ["selection"]
sends_to = [{ host = "example.com", inputs = ["to"] }]
ai = "offered"
ai_description = "Moves things."
timeout_ms = 1000
state = "ready"

[[operations.input]]
name = "to"
label = "To"
accepts = { kind = "text" }

[[operations.input]]
name = "all"
label = "All"
accepts = { kind = "flag" }
"#;

fn call() -> ResolvedCall {
    ResolvedCall {
        tool_input: None,
        ..canonical::call()
    }
}

/// The call after the check, for an entry with its risk.
fn checked(caller: Caller, call: ResolvedCall) -> CheckedCall {
    let mut entry: ActionSpec = toml::from_str(ENTRY).unwrap();
    entry.operations[0].risk = call.risk;
    let operation = Operation::of(&entry, &OperationId::fixed("move")).unwrap();
    operation.check(&caller, Trigger::Enter, call).unwrap()
}

fn step(tool_call: &'static str) -> Caller {
    Caller::Assistant {
        conversation: ConversationId::fixed("chat"),
        tool_call: ToolCallId::fixed(tool_call),
    }
}

/// As the step that every card here belongs to.
fn asked(call: ResolvedCall) -> CheckedCall {
    checked(step("one"), call)
}

fn started(call: ResolvedCall) -> CheckedCall {
    checked(Caller::Person, call)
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
        result_goes_to: None,
        choices: CHOICES.to_vec(),
    };
    let id = ApprovalId::fixed("card");
    PendingApproval::new(id, question, &asked(call), after(0)).unwrap()
}

fn approval() -> Approval {
    let mut card = pending(call());
    card.shown(after(1));
    match card.answer(ApprovalChoice::RunAndShow, tap(after(2))) {
        Ok(Answered::Run(approval)) => approval,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_card_follows_from_the_call() {
    let pending = pending(call());
    let card = pending.card();
    assert_eq!(card.call, call());
    assert_eq!(card.number, CallHash::of(&call()).request_number());
    assert_eq!(card.reach, Reach::Outside);
    let lifetime = LIFETIME.as_millis() as i64;
    assert_eq!(card.expires_at, Timestamp(after(0).now.0 + lifetime));
}

#[test]
fn it_opens_exactly_the_call_that_was_shown() {
    let granted = approval().redeem(asked(call()), after(299)).unwrap();
    let call_again = granted.call.recheck(&call().targets).unwrap();
    assert_eq!(call_again, call());
}

#[test]
fn another_call_is_refused() {
    let mut other = call();
    other.targets[0]
        .facts
        .insert("bytes".to_owned(), 641_u32.into());
    let refused = approval().redeem(asked(other), after(1));
    assert_eq!(refused.unwrap_err(), ApprovalError::OtherCall);
}

#[test]
fn another_step_or_another_chat_is_refused() {
    let elsewhere = Caller::Assistant {
        conversation: ConversationId::fixed("other"),
        tool_call: ToolCallId::fixed("one"),
    };
    for other in [step("two"), elsewhere, Caller::Person] {
        let refused = approval().redeem(checked(other, call()), after(1));
        assert_eq!(refused.unwrap_err(), ApprovalError::OtherStep);
    }
}

/// A call for a person was never asked whether a model may have it.
#[test]
fn a_call_that_was_checked_for_a_person_gets_no_card() {
    let question = pending(call()).card().question.clone();
    let id = ApprovalId::fixed("card");
    let refused = PendingApproval::new(id, question, &started(call()), after(0));
    assert_eq!(refused.unwrap_err(), ApprovalError::OtherStep);
}

#[test]
fn it_expires_after_five_minutes() {
    let refused = approval().redeem(asked(call()), after(300));
    assert_eq!(refused.unwrap_err(), ApprovalError::Expired);
}

#[test]
fn a_target_that_changed_after_the_approval_stops_the_call() {
    let granted = approval().redeem(asked(call()), after(1)).unwrap();
    let mut now = call().targets;
    now[1] = Target::new(TargetKind::File, "/tmp/c", "c");
    let Err(Problem::Changed { changes }) = granted.call.recheck(&now) else {
        panic!("it ran");
    };
    assert_eq!(changes.len(), 2, "one is gone and one is new");
}

/// One by one, also when the rest is still the same.
#[test]
fn the_second_look_covers_every_target() {
    let granted = || approval().redeem(asked(call()), after(1)).unwrap().call;
    let targets = call().targets;
    let wanted: Vec<_> = targets
        .iter()
        .map(|target| (target.kind, target.id.clone()))
        .collect();
    let told: Vec<_> = granted()
        .wanted()
        .map(|(kind, id)| (kind, id.to_owned()))
        .collect();
    assert_eq!(told, wanted);

    let another = Target::new(TargetKind::File, "/tmp/c", "c");
    let mut folder = targets.clone();
    folder[1].kind = TargetKind::Folder;
    for now in [
        Vec::new(),
        targets[..1].to_vec(),
        targets[1..].to_vec(),
        [targets.clone(), vec![another]].concat(),
        folder,
    ] {
        let stopped = granted().recheck(&now);
        assert!(matches!(stopped, Err(Problem::Changed { .. })), "{now:?}");
    }
    let mut backwards = targets;
    backwards.reverse();
    assert!(granted().recheck(&backwards).is_ok());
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
    for choice in CHOICES {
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
            shown_for(Duration::from_millis(100)),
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

        let answered = card.answer(choice, tap(after(61))).unwrap();
        let expected = match answered {
            Answered::Run(_) => {
                choice == ApprovalChoice::RunAndShow || choice == ApprovalChoice::RunAndSend
            }
            Answered::Skipped => choice == ApprovalChoice::Skip,
            Answered::Stopped => choice == ApprovalChoice::Stop,
        };
        assert!(expected, "{choice:?}");
        let again = answer(&mut card, tap(after(62)));
        assert_eq!(again, ApprovalError::Missing);
    }

    for choice in [ApprovalChoice::RunAndShow, ApprovalChoice::RunAndSend] {
        let mut card = pending(destroys());
        card.shown(after(1));
        let early = hold(shown_for(CARD_DEAF - TICK), 10 * HOLD);
        let refused = card.answer(choice, early);
        assert_eq!(refused.unwrap_err(), ApprovalError::TooEarly);
        for short in [tap(after(9)), hold(after(9), HOLD - TICK)] {
            let refused = card.answer(choice, short);
            assert_eq!(refused.unwrap_err(), ApprovalError::HeldTooShort);
        }
        let read = hold(shown_for(CARD_DEAF + TICK), HOLD);
        assert!(card.answer(choice, read).is_ok());
    }
    // It takes no hold to leave something alone.
    for choice in [ApprovalChoice::Skip, ApprovalChoice::Stop] {
        let mut card = pending(destroys());
        card.shown(after(1));
        assert!(card.answer(choice, tap(after(9))).is_ok());
    }
}

/// Every answer there is.
const CHOICES: [ApprovalChoice; 4] = [
    ApprovalChoice::RunAndShow,
    ApprovalChoice::RunAndSend,
    ApprovalChoice::Skip,
    ApprovalChoice::Stop,
];

/// The same for what the person started. There the key that prepared the call is
/// often still down when the call appears.
#[test]
fn a_press_answers_only_what_was_already_shown() {
    let start =
        |call, press, shown| UncheckedCall::by_person(started(call), press, shown).map(drop);
    let asks = || call().confirm("Really?");
    // It changes nothing and still wants an answer.
    let reads = || ResolvedCall {
        risk: Risk::Read,
        ..asks()
    };
    let shown = Some(after(1));
    for wants_more in [asks(), reads(), destroys()] {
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
        UncheckedCall::by_person(started(destroys()), press, shown).map(drop)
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
    const { assert!(Copies::<CheckedCall>::ANSWER) };
}
