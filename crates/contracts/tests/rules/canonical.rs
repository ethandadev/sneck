use std::collections::BTreeSet;

use proptest::prelude::*;
use serde_json::{Map, Value, json};
use sneck_contracts::action::{
    Input, InputSource, OperationRef, ReadSource, ResolvedCall, Risk, Target, TargetKind,
};
use sneck_contracts::canonical::{encode, hash};
use sneck_contracts::names::{ActionId, CallHash, FieldName, HostName, OperationId};
use sneck_contracts::value::Json;

/// With something in every field.
pub fn call() -> ResolvedCall {
    let action = ActionId::fixed("move-things");
    ResolvedCall {
        operation: OperationRef::built_in(action, OperationId::fixed("move")),
        risk: Risk::Change,
        does: "Moves 2 things".to_owned(),
        confirm: Some("Really?".to_owned()),
        input: Input::default()
            .with("to", "\u{e9}", InputSource::Typed)
            .with("all", true, InputSource::Default),
        tool_input: Some(Json(json!({"page": [1.5, null]}))),
        reads: Vec::new(),
        targets: vec![
            Target::new(TargetKind::File, "/tmp/a", "a")
                .fact("bytes", 640_u32)
                .show("Text"),
            Target::new(TargetKind::File, "/tmp/b", "b").fact("bytes", 1_u32),
        ],
        sends: Vec::new(),
        notes: Vec::new(),
    }
    .read(ReadSource::Selection, "The text you selected")
    .send(HostName::fixed("example.com"), vec![FieldName::fixed("to")])
    .note("Size not available")
}

/// The hash comes from a separate encoder in Python, written from the table in
/// `canonical.rs`. If it has to change, raise the number in the purpose.
#[test]
fn the_hash_of_a_known_call_never_changes() {
    let found = CallHash::of(&call());
    assert_eq!(
        found.as_str(),
        "c28ca48897091c3c71cacc2e24b74df75bae565da1ed72a169c42921720f8a73"
    );
    assert_eq!(found.request_number(), "C28C");
}

/// Every place in the value that can be different, each changed on its own.
fn changed_once(value: &Value) -> Vec<Value> {
    match value {
        Value::Null => vec![json!("x"), json!(false)],
        Value::Bool(flag) => vec![json!(!flag)],
        Value::Number(number) => vec![
            match number.as_i64() {
                Some(whole) => json!(whole + 1),
                None => json!(number.as_f64().unwrap() + 1.0),
            },
            json!(number.to_string()),
        ],
        Value::String(text) => vec![json!(format!("{text} ")), json!(text.to_uppercase() + "x")],
        Value::Array(items) => {
            let mut all = vec![Value::Array([items.clone(), vec![Value::Null]].concat())];
            for index in 0..items.len() {
                let mut fewer = items.clone();
                fewer.remove(index);
                all.push(Value::Array(fewer));
                for changed in changed_once(&items[index]) {
                    let mut one = items.clone();
                    one[index] = changed;
                    all.push(Value::Array(one));
                }
            }
            if items.len() > 1 {
                all.push(Value::Array(items.iter().rev().cloned().collect()));
            }
            all
        }
        Value::Object(map) => {
            let mut all = Vec::new();
            for (key, old) in map {
                let mut without = map.clone();
                without.remove(key);
                all.push(Value::Object(without.clone()));
                without.insert(format!("{key}x"), old.clone());
                all.push(Value::Object(without));
                for changed in changed_once(old) {
                    let mut one = map.clone();
                    one.insert(key.clone(), changed);
                    all.push(Value::Object(one));
                }
            }
            all
        }
    }
}

#[test]
fn a_change_anywhere_in_a_call_changes_the_hash() {
    let value = serde_json::to_value(call()).unwrap();
    let mut seen = BTreeSet::from([hash("test", &value)]);
    let changes = changed_once(&value);
    assert!(changes.len() > 100);
    for changed in changes {
        assert!(seen.insert(hash("test", &changed)), "{changed}");
    }
}

#[test]
fn a_changed_target_changes_the_hash() {
    let before = CallHash::of(&call());
    let changes: [fn(&mut Target); 6] = [
        |target| target.kind = TargetKind::Folder,
        |target| target.id.push('b'),
        |target| target.name.push('b'),
        |target| *target.facts.get_mut("bytes").unwrap() = 641_u32.into(),
        |target| drop(target.facts.insert("changed_at".to_owned(), 1_i64.into())),
        |target| target.shown.clear(),
    ];
    for change in changes {
        let mut changed = call();
        change(&mut changed.targets[0]);
        assert_ne!(CallHash::of(&changed), before, "{changed:?}");
    }
    let mut one_more = call();
    one_more
        .targets
        .push(Target::new(TargetKind::File, "/tmp/c", "c"));
    assert_ne!(CallHash::of(&one_more), before);
}

#[test]
fn the_purpose_keeps_hashes_apart() {
    assert_ne!(hash("one", &1), hash("two", &1));
    assert_eq!(
        hash("one", &json!({"a": 1, "b": 2})),
        hash("one", &json!({"b": 2, "a": 1}))
    );
}

/// Reads one value back. If this works for every value, then no two values can
/// have the same bytes.
fn decode(bytes: &mut &[u8]) -> Value {
    fn take<'a>(bytes: &mut &'a [u8], count: usize) -> &'a [u8] {
        let (taken, rest) = bytes.split_at(count);
        *bytes = rest;
        taken
    }
    fn length(bytes: &mut &[u8]) -> usize {
        u64::from_be_bytes(take(bytes, 8).try_into().unwrap()) as usize
    }
    fn text(bytes: &mut &[u8]) -> String {
        let count = length(bytes);
        String::from_utf8(take(bytes, count).to_vec()).unwrap()
    }
    match take(bytes, 1)[0] {
        b'n' => Value::Null,
        b'f' => Value::Bool(false),
        b't' => Value::Bool(true),
        b'i' => Value::Number(text(bytes).parse().unwrap()),
        b'd' => json!(f64::from_be_bytes(take(bytes, 8).try_into().unwrap())),
        b's' => Value::String(text(bytes)),
        b'l' => (0..length(bytes)).map(|_| decode(bytes)).collect(),
        b'm' => {
            let mut map = Map::new();
            for _ in 0..length(bytes) {
                assert_eq!(take(bytes, 1), b"s");
                let key = text(bytes);
                map.insert(key, decode(bytes));
            }
            Value::Object(map)
        }
        other => panic!("{other}"),
    }
}

fn any_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        any::<f64>()
            .prop_filter("JSON has no infinity", |one| one.is_finite())
            .prop_map(Value::from),
        ".*".prop_map(Value::String),
    ];
    leaf.prop_recursive(4, 40, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(Value::Array),
            prop::collection::btree_map(".*", inner, 0..6)
                .prop_map(|map| Value::Object(map.into_iter().collect())),
        ]
    })
}

proptest! {
    #[test]
    fn every_value_can_be_read_back_from_its_bytes(value in any_value()) {
        let bytes = encode(&value);
        let mut rest = bytes.as_slice();
        prop_assert_eq!(decode(&mut rest), value);
        prop_assert!(rest.is_empty());
    }
}
