//! What stands between the steps of an operation: the calls behind the buttons
//! of a screen, and what an undo asks before it runs.

use sneck_contracts::action::{
    Difference, Input, InputSource, Invocation, OperationRef, ResolvedCall, Screen, Takes, Target,
    TargetKind, Undo, compare,
};
use sneck_contracts::names::{ActionId, FieldName, HandlerId, OperationId};
use sneck_contracts::problem::Problem;

use crate::canonical;

fn delete(item: &str) -> Invocation {
    Invocation {
        operation: OperationRef::built_in(ActionId::fixed("todos"), OperationId::fixed("delete")),
        input: Input::default().with("item", item, InputSource::Earlier),
    }
}

/// An event names a button only by this id, so two buttons with one id would
/// start the call of each other.
#[test]
fn each_call_of_a_screen_has_an_id_of_its_own() {
    let other_source = Invocation {
        input: Input::default().with("item", "a", InputSource::Typed),
        ..delete("a")
    };
    let mut other_operation = delete("a");
    other_operation.operation.operation = OperationId::fixed("finish");
    let title = || Takes::Value(FieldName::fixed("title"));
    let calls = [
        (delete("a"), Takes::Nothing),
        (delete("b"), Takes::Nothing),
        (delete("a"), Takes::Form),
        (delete("a"), title()),
        (delete("a"), Takes::Value(FieldName::fixed("date"))),
        (other_source, Takes::Nothing),
        (other_operation, Takes::Nothing),
    ];
    let mut screen = Screen::default();
    let draw = |screen: &mut Screen, does: &str| -> Vec<HandlerId> {
        let calls = calls.iter().cloned().enumerate();
        calls
            .map(|(number, (call, takes))| screen.on(call, takes, format!("{does} {number}")))
            .collect()
    };
    let ids = draw(&mut screen, "Does");
    assert_eq!(screen.calls.len(), calls.len());
    for (number, (id, (call, takes))) in ids.iter().zip(&calls).enumerate() {
        let kept = &screen.calls[id];
        assert_eq!((&kept.call, &kept.takes), (call, takes));
        assert_eq!(kept.does, format!("Does {number}"));
    }
    // Drawn again, also with other words, it is the same button.
    assert_eq!(draw(&mut Screen::default(), "Really does"), ids);
    assert_eq!(draw(&mut screen, "Does"), ids);
}

#[test]
#[should_panic(expected = "a button without a sentence")]
fn a_button_says_what_it_does() {
    Screen::default().on(delete("a"), Takes::Nothing, " ");
}

/// The bar beside the second button would show the sentence of the first.
#[test]
#[should_panic(expected = "one call with two sentences")]
fn one_call_has_one_sentence_in_a_screen() {
    let mut screen = Screen::default();
    screen.on(delete("a"), Takes::Nothing, "Deletes Milk");
    screen.on(delete("a"), Takes::Nothing, "Finishes Milk");
}

fn file(path: &str) -> Target {
    let target = Target::new(TargetKind::File, path, path);
    target.fact("bytes", 5_u32).fact("id", "1")
}

/// Each line has what an operation left behind or was approved for, what is
/// there now, and what `compare` says to that.
fn changes() -> Vec<(Vec<Target>, Vec<Target>, Vec<&'static str>)> {
    let (a, b) = (|| file("/tmp/a"), || file("/tmp/b"));
    let without_id = Target::new(TargetKind::File, "/tmp/a", "a").fact("bytes", 5_u32);
    let mut other_name = a().show("5 bytes");
    other_name.name = "Another name".to_owned();
    let mut folder = a();
    folder.kind = TargetKind::Folder;
    vec![
        (vec![], vec![], vec![]),
        (vec![a(), b()], vec![b(), a()], vec![]),
        (vec![a()], vec![other_name], vec![]),
        (vec![a()], vec![], vec!["missing"]),
        (vec![a(), b()], vec![a()], vec!["missing"]),
        (vec![a(), b()], vec![b()], vec!["missing"]),
        (vec![a()], vec![folder], vec!["missing", "new"]),
        (vec![a()], vec![a().fact("bytes", 6_u32)], vec!["bytes"]),
        (vec![a()], vec![without_id.clone()], vec!["id"]),
        (vec![without_id], vec![a()], vec!["id"]),
        (vec![a()], vec![a(), b()], vec!["new"]),
        (vec![], vec![a()], vec!["new"]),
        (vec![a()], vec![a(), a()], vec!["new"]),
    ]
}

#[test]
fn every_difference_is_found() {
    for (before, now, expected) in changes() {
        let found = compare(&before, &now);
        let found: Vec<_> = found
            .iter()
            .map(|change| match &change.what {
                Difference::Missing => "missing",
                Difference::New => "new",
                Difference::Fact { name, .. } => name,
            })
            .collect();
        assert_eq!(found, expected, "{before:?}\n{now:?}");
    }
}

/// Only something more than what was left behind is fine.
#[test]
fn an_undo_stops_if_what_was_left_behind_is_no_longer_there() {
    for (left, now, changes) in changes() {
        let undo = Undo {
            call: delete("a"),
            left,
        };
        let call = ResolvedCall {
            targets: now,
            ..canonical::call()
        };
        let fits = undo.still_fits(&call);
        if changes.iter().all(|change| *change == "new") {
            assert_eq!(fits, Ok(()));
            continue;
        }
        let Err(Problem::Changed { changes: found }) = fits else {
            panic!("{changes:?}: {fits:?}");
        };
        assert!(found.iter().all(|change| change.what != Difference::New));
        assert!(!found.is_empty());
    }
}
