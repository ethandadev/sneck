//! One example of every message, checked while it is added: it comes back from
//! JSON as it was, also when every empty field is left out and an unknown one
//! is there.

mod builder;
mod extension;
mod interface;
pub mod parts;
mod values;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sneck_contracts::message::common::{Cancel, Hello, Welcome};
use sneck_contracts::message::{Channel, Message, Request, RequestId};

#[derive(Default)]
pub struct Samples {
    params: BTreeMap<(String, &'static str), Vec<Value>>,
    replies: BTreeMap<(String, &'static str), Vec<Value>>,
    /// Values outside of messages, by their TypeScript type.
    others: BTreeMap<&'static str, Vec<Value>>,
}

impl Samples {
    pub fn all() -> Self {
        let mut samples = Self::default();
        for channel in Channel::ALL {
            samples.request(channel, Hello { protocol: 1 }, Welcome { protocol: 1 });
            samples.notice(channel, Cancel { id: RequestId(3) });
        }
        interface::add(&mut samples);
        extension::add(&mut samples);
        builder::add(&mut samples);
        values::add(&mut samples);
        samples
    }

    fn notice<M: Message + PartialEq + Debug>(&mut self, channel: Channel, message: M) {
        let key = (format!("{channel:?}"), M::METHOD);
        self.params.entry(key).or_default().push(trip(&message));
    }

    fn request<M>(&mut self, channel: Channel, message: M, reply: M::Reply)
    where
        M: Request + PartialEq + Debug,
        M::Reply: PartialEq + Debug,
    {
        self.notice(channel, message);
        let key = (format!("{channel:?}"), M::METHOD);
        self.replies.entry(key).or_default().push(trip(&reply));
    }

    fn other<T>(&mut self, type_name: &'static str, value: T)
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
    {
        self.others.entry(type_name).or_default().push(trip(&value));
    }

    pub fn to_typescript(&self) -> String {
        let mut out = "\
// Written by the tests of crates/contracts: one example of every message, as
// serde writes it. Do not edit it by hand.

import type * as sneck from \"./index.ts\";

type Requests<T extends { [M in keyof T]: { params: unknown; reply: unknown } }> = {
  [M in keyof T]: { params: T[M][\"params\"][]; replies: T[M][\"reply\"][] };
};
type Notices<T extends { [M in keyof T]: { params: unknown } }> = {
  [M in keyof T]: T[M][\"params\"][];
};
"
        .to_owned();
        let write = |value: &dyn erased::Json| value.pretty();
        for channel in Channel::ALL {
            let name = format!("{channel:?}");
            let mut requests = BTreeMap::new();
            let mut notices = BTreeMap::new();
            for ((of, method), params) in &self.params {
                if *of != name {
                    continue;
                }
                match self.replies.get(&(name.clone(), *method)) {
                    Some(replies) => {
                        let both = BTreeMap::from([("params", params), ("replies", replies)]);
                        requests.insert(*method, both);
                    }
                    None => {
                        notices.insert(*method, params);
                    }
                }
            }
            let lower = name.to_lowercase();
            let _ = writeln!(
                out,
                "\nexport const {lower}Requests: Requests<sneck.{name}Requests> = {};",
                write(&requests)
            );
            let _ = writeln!(
                out,
                "\nexport const {lower}Notices: Notices<sneck.{name}Notices> = {};",
                write(&notices)
            );
        }
        for (type_name, values) in &self.others {
            let mut name = type_name.to_string();
            name[..1].make_ascii_lowercase();
            let _ = writeln!(
                out,
                "\nexport const {name}Samples: sneck.{type_name}[] = {};",
                write(values)
            );
        }
        out
    }
}

/// Lets one closure write values of different types.
mod erased {
    pub trait Json {
        fn pretty(&self) -> String;
    }

    impl<T: serde::Serialize> Json for T {
        fn pretty(&self) -> String {
            serde_json::to_string_pretty(self).unwrap()
        }
    }
}

fn trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) -> Value {
    let json = serde_json::to_value(value).unwrap();
    let read = |json: Value| -> T { serde_json::from_value(json).unwrap() };
    assert_eq!(read(json.clone()), *value);

    let text = serde_json::to_string(value).unwrap();
    assert_eq!(serde_json::from_str::<T>(&text).unwrap(), *value);

    let mut short = json.clone();
    drop_empty(&mut short);
    assert_eq!(read(short), *value, "with every empty field left out");
    json
}

fn drop_empty(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|_, value| !value.is_null());
            map.values_mut().for_each(drop_empty);
        }
        Value::Array(items) => items.iter_mut().for_each(drop_empty),
        _ => {}
    }
}

/// The names of all variants of an enum that serde tags with `tag`.
fn variants<T: DeserializeOwned>(tag: &str) -> BTreeSet<String> {
    let unknown = Value::Object([(tag.to_owned(), "?".into())].into_iter().collect());
    let error = serde_json::from_value::<T>(unknown)
        .err()
        .unwrap()
        .to_string();
    let (_, names) = error.split_once("expected").unwrap();
    names
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn tags(values: &[Value], tag: &str) -> BTreeSet<String> {
    let tag_of = |value: &Value| Some(value.get(tag)?.as_str()?.to_owned());
    values.iter().filter_map(tag_of).collect()
}

#[test]
fn every_message_has_a_sample() {
    let samples = Samples::all();
    for channel in Channel::ALL {
        for method in channel.methods() {
            let key = (format!("{channel:?}"), method.name);
            assert!(samples.params.contains_key(&key), "{key:?}");
            assert_eq!(
                samples.replies.contains_key(&key),
                method.is_request,
                "{key:?}"
            );
        }
    }
    for (channel, method) in samples.params.keys() {
        let known = Channel::ALL
            .into_iter()
            .find(|known| format!("{known:?}") == *channel)
            .and_then(|channel| channel.method(method));
        assert!(known.is_some(), "{channel} {method}");
    }
}

#[test]
fn every_variant_has_a_sample() {
    use sneck_contracts::action::FieldKind;
    use sneck_contracts::message::interface::operation::Started;
    use sneck_contracts::problem::Problem;
    use sneck_contracts::storage::StoreError;
    use sneck_contracts::view::{EventValue, LoadState, Part, PictureSource, ViewChange};

    let samples = Samples::all();
    let of = |name: &str| &samples.others[name];
    let inside = |name: &str, field: &str| -> Vec<Value> {
        of(name)
            .iter()
            .filter_map(|value| value.get(field).cloned())
            .collect()
    };
    let started = &samples.replies[&("Interface".to_owned(), "operation.start")];
    for (all, seen) in [
        (variants::<Part>("kind"), tags(of("Node"), "kind")),
        (
            variants::<ViewChange>("change"),
            tags(of("ViewChange"), "change"),
        ),
        (
            variants::<LoadState>("state"),
            tags(of("LoadState"), "state"),
        ),
        (
            variants::<EventValue>("kind"),
            tags(of("EventValue"), "kind"),
        ),
        (
            variants::<PictureSource>("from"),
            tags(&inside("Picture", "source"), "from"),
        ),
        (variants::<Problem>("code"), tags(of("Problem"), "code")),
        (
            variants::<StoreError>("why"),
            tags(&inside("Problem", "reason"), "why"),
        ),
        (
            variants::<FieldKind>("kind"),
            tags(&inside("InputField", "accepts"), "kind"),
        ),
        (variants::<Started>("kind"), tags(started, "kind")),
    ] {
        assert!(all.len() > 2);
        assert_eq!(all, seen);
    }
}

#[test]
fn a_receiver_ignores_what_it_does_not_know() {
    let newer = serde_json::json!({"protocol": 1, "added_later": [1, 2]});
    assert_eq!(
        serde_json::from_value::<Hello>(newer).unwrap(),
        Hello { protocol: 1 }
    );
}
