//! Holds the catalog, the files in `spec/` and the code of the actions to the
//! rules in `docs/design/action-rules.md`.
//!
//! `mistakes` breaks each rule on purpose, so that none can stop working
//! unnoticed.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "clippy.toml is for the actions, and these tests read their files"
)]

mod mistakes;
mod operations;
mod reads;
mod rules;
mod searches;
mod words;

use rules::{Milestone, Registry};

#[test]
fn the_registry_keeps_every_rule() {
    assert_eq!(Registry::real().faults(), Vec::<String>::new());
}

#[test]
fn the_launcher_gets_every_action_with_its_code() {
    let actions = sneck_actions::actions();
    assert_eq!(actions.len(), 100);
    for action in actions {
        assert_eq!(action.spec.id, action.handlers.action);
    }
}

/// Run before a release, here of milestone 2a:
/// `SNECK_MILESTONE=2a cargo test -p sneck-actions --test registry -- --ignored`
#[test]
#[ignore = "fails until every operation due in SNECK_MILESTONE is ready"]
fn everything_due_is_ready() {
    let name = std::env::var("SNECK_MILESTONE").expect("SNECK_MILESTONE is 1, 2a, 2b or 2c");
    let milestone: Milestone = serde_json::from_value(name.into()).unwrap();
    assert_eq!(Registry::real().missing(milestone), Vec::<String>::new());
}

#[test]
fn a_milestone_waits_for_what_is_due_and_not_for_what_comes_later() {
    use Milestone::{First, SecondB, SecondC};
    let mut registry = Registry::real();
    let waits = |registry: &Registry, milestone, operation| {
        let missing = registry.missing(milestone);
        missing.iter().any(|name| name == operation)
    };
    assert!(waits(&registry, First, "hash-text-or-a-file: hash-text"));
    assert!(!waits(&registry, First, "hash-text-or-a-file: hash-file"));
    assert!(!waits(&registry, First, "read-text-aloud: speak"));
    assert!(waits(&registry, SecondB, "read-text-aloud: speak"));
    assert!(waits(&registry, SecondC, "hash-text-or-a-file: hash-file"));

    registry.action(16).operations[0].state = sneck_contracts::action::State::Ready;
    assert!(!waits(&registry, First, "hash-text-or-a-file: hash-text"));
}
