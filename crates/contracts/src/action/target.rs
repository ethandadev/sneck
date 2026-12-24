use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::capability::is_link_file;
use crate::value::Value;

/// Set by `Target::opened`.
const OPENS: &str = "opens";
/// Set by `Target::renamed`.
const NEW_NAME: &str = "new_name";

/// One exact thing that a call touches.
///
/// The types in `capability` make their own targets, for example
/// `RunningApp::target`, so that the same thing always carries the same facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Target {
    pub kind: TargetKind,
    /// Tells it apart from others of its kind: a full path, a process id with
    /// its start time, a device id.
    pub id: String,
    /// The name to show. Never empty.
    pub name: String,
    /// What must still be true when the call runs, for example the size and
    /// the time of the last change of a file. Whatever the person decides by
    /// has to be here, also when `shown` has a nicer form of it.
    ///
    /// On a file or a folder, `opens` and `new_name` say what the call does with
    /// it. They are part of what gets approved, but they are no facts about the
    /// file, so nothing compares them. See `Target::opened` and `Target::renamed`.
    pub facts: BTreeMap<String, Value>,
    /// More to show. It is part of what gets approved, but it may differ later
    /// without stopping the call.
    pub shown: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum TargetKind {
    App,
    /// What was last copied, with its number as a fact, or the clipboard itself
    /// for a call that only writes to it.
    Clipboard,
    /// This one, for a call that locks it, keeps it awake or ends the session.
    /// `Clock::boot` is a fact that fits the last of these.
    Computer,
    /// A speaker or a microphone.
    Device,
    Drive,
    /// An extension, with its `ExtensionId` as the id and its pinned commit as
    /// the fact `commit`. The call of its tool names exactly this one.
    Extension,
    File,
    Folder,
    /// An address that is opened, with the whole address as its id. Where a web
    /// address leads has to be in `sends` as well, and any other kind in `opens`
    /// of the entry.
    Link,
    Process,
    /// Something saved in Sneck, such as a to-do. See `Record::target`.
    Record,
    Setting,
    Trash,
    Window,
}

impl Target {
    /// Something without a name, such as a file called " ", shows its id.
    pub fn new(kind: TargetKind, id: impl Into<String>, name: impl Into<String>) -> Self {
        let (id, mut name) = (id.into(), name.into());
        if name.trim().is_empty() {
            name.clone_from(&id);
        }
        Self {
            kind,
            id,
            name,
            facts: BTreeMap::new(),
            shown: Vec::new(),
        }
    }

    #[must_use]
    pub fn fact(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.facts.insert(name.to_owned(), value.into());
        self
    }

    #[must_use]
    pub fn show(mut self, text: impl Into<String>) -> Self {
        self.shown.push(text.into());
        self
    }

    /// For a file or a folder that the call opens. The guard opens no other, and
    /// the reach of the call goes by it.
    #[must_use]
    pub fn opened(self) -> Self {
        self.fact(OPENS, true)
    }

    /// For a file that the call gives this name in the same folder. The card shows
    /// the name, and the guard gives the file no other.
    #[must_use]
    pub fn renamed(self, name: &str) -> Self {
        self.fact(NEW_NAME, name).show(format!("New name: {name}"))
    }

    pub(super) fn is_a_file(&self) -> bool {
        matches!(self.kind, TargetKind::File | TargetKind::Folder)
    }

    pub(super) fn opens(&self) -> bool {
        self.is_a_file() && self.facts.get(OPENS) == Some(&Value::Flag(true))
    }

    pub(super) fn new_name(&self) -> Option<&str> {
        match self.facts.get(NEW_NAME) {
            Some(Value::Text(name)) if self.is_a_file() => Some(name),
            _ => None,
        }
    }

    /// The call opens a file that only stands for something else. See
    /// `is_link_file`.
    pub(super) fn opens_a_stand_in(&self) -> bool {
        self.opens() && (is_link_file(&self.id) || self.facts.contains_key("leads_to"))
    }

    /// The facts without what the call does.
    pub(super) fn known(&self) -> impl Iterator<Item = (&String, &Value)> {
        let of_the_call = |name: &str| self.is_a_file() && [OPENS, NEW_NAME].contains(&name);
        self.facts
            .iter()
            .filter(move |(name, _)| !of_the_call(name))
    }

    /// Whether both are the same thing with the same facts.
    pub(super) fn is(&self, other: &Self) -> bool {
        (self.kind, &self.id) == (other.kind, &other.id) && self.known().eq(other.known())
    }
}

/// One way in which a target is not what it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Change {
    /// The name of the target.
    pub target: String,
    pub what: Difference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[ts(optional_fields = nullable)]
pub enum Difference {
    /// It is gone.
    Missing,
    /// It was not there before.
    New,
    /// One fact differs, or is there on one side only.
    Fact {
        name: String,
        before: Option<Value>,
        now: Option<Value>,
    },
}

/// Compares targets by kind and id, in any order. The name, what is only shown
/// and what the call does with a file do not count. One target stands for one
/// thing, so a second one with the same id is new.
pub fn compare(before: &[Target], now: &[Target]) -> Vec<Change> {
    let change = |target: &Target, what| Change {
        target: target.name.clone(),
        what,
    };
    let mut changes = Vec::new();
    let mut rest: Vec<&Target> = now.iter().collect();
    for old in before {
        let same = |new: &&Target| new.kind == old.kind && new.id == old.id;
        let Some(place) = rest.iter().position(same) else {
            changes.push(change(old, Difference::Missing));
            continue;
        };
        let new = rest.remove(place);
        let (before, now): (BTreeMap<_, _>, BTreeMap<_, _>) =
            (old.known().collect(), new.known().collect());
        let names: BTreeSet<_> = before.keys().chain(now.keys()).copied().collect();
        for name in names {
            let (before, now) = (before.get(name).copied(), now.get(name).copied());
            if before != now {
                changes.push(change(
                    old,
                    Difference::Fact {
                        name: name.clone(),
                        before: before.cloned(),
                        now: now.cloned(),
                    },
                ));
            }
        }
    }
    changes.extend(rest.into_iter().map(|new| change(new, Difference::New)));
    changes
}
