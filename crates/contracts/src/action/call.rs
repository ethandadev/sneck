use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::operation::reach;
use super::{
    AiUse, Caller, Input, OperationRef, OperationSpec, Reach, ReadSource, Risk, Target, TargetKind,
    Trigger, compare,
};
use crate::approval::{ApprovalError, Hold};
use crate::names::{Destination, FieldName, HostName};
use crate::problem::Problem;
use crate::value::Json;

/// What `prepare` found out: exactly what would happen, to what, and what would
/// leave the computer. Code writes every word of it. The approval card shows
/// it, and its hash is what gets approved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ResolvedCall {
    pub operation: OperationRef,
    pub risk: Risk,
    /// One sentence with the exact numbers, such as "Deletes 3 items, 5.2 MB".
    pub does: String,
    /// Asks for a second press although nothing is destroyed, such as "Hidden
    /// item. Use it?".
    pub confirm: Option<String>,
    pub input: Input,
    /// What an extension's tool gets, exactly as the model wrote it. `input` is
    /// empty then. Nothing for a built-in operation.
    pub tool_input: Option<Json>,
    pub reads: Vec<ReadNote>,
    pub targets: Vec<Target>,
    pub sends: Vec<Outgoing>,
    /// What else the person should know, such as "Size not available".
    pub notes: Vec<String>,
}

/// Something private that went into this call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReadNote {
    pub from: ReadSource,
    /// For example "The text you copied at 14:01, 640 characters".
    pub what: String,
}

/// What this one call sends to one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Outgoing {
    pub to: Destination,
    /// The inputs whose words go there, exactly as they stand in the call. Empty
    /// if nothing typed goes there.
    pub inputs: Vec<FieldName>,
}

/// What the person has to do before a call runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// One press is enough.
    Press,
    /// The call was shown with its question, and then comes a second press.
    SecondPress,
    /// The call was shown, and then the key is held.
    Hold,
}

impl ResolvedCall {
    /// How far this one call reaches. It can stop short of what the registry
    /// allows, for example when today's rates are already here.
    pub fn reach(&self) -> Reach {
        if self.operation.extension.is_some() {
            Reach::Unseen
        } else {
            reach(self.risk, !self.sends.is_empty())
        }
    }

    pub fn needs(&self) -> Needs {
        match (self.risk, &self.confirm) {
            (Risk::Destroy, _) => Needs::Hold,
            (_, Some(_)) => Needs::SecondPress,
            (_, None) => Needs::Press,
        }
    }

    /// Whether the person was told about this link: where a web link leads is in
    /// `sends`, and any other one is a target. A file is opened by its path.
    pub(super) fn names_link(&self, link: &str) -> bool {
        match scheme(link).as_deref() {
            Some("http" | "https") => Destination::of_link(link)
                .is_some_and(|place| self.sends.iter().any(|outgoing| outgoing.to == place)),
            Some("file") | None => false,
            Some(_) => self
                .targets
                .iter()
                .any(|target| target.kind == TargetKind::Link && target.id == link),
        }
    }

    #[must_use]
    pub fn does(mut self, sentence: impl Into<String>) -> Self {
        self.does = sentence.into();
        self
    }

    #[must_use]
    pub fn confirm(mut self, question: impl Into<String>) -> Self {
        self.confirm = Some(question.into());
        self
    }

    #[must_use]
    pub fn read(mut self, from: ReadSource, what: impl Into<String>) -> Self {
        self.reads.push(ReadNote {
            from,
            what: what.into(),
        });
        self
    }

    #[must_use]
    pub fn target(mut self, target: Target) -> Self {
        self.targets.push(target);
        self
    }

    #[must_use]
    pub fn send(mut self, to: impl Into<Destination>, inputs: Vec<FieldName>) -> Self {
        let to = to.into();
        self.sends.push(Outgoing { to, inputs });
        self
    }

    #[must_use]
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

/// The part before the colon. Nothing if it is not written plainly.
fn scheme(link: &str) -> Option<String> {
    let (scheme, _) = link.split_once(':')?;
    let plain = scheme.starts_with(|one: char| one.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || b"+-.".contains(&one));
    plain.then(|| scheme.to_ascii_lowercase())
}

/// What the person did to start a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// Enter, a click or a key, before the call was shown.
    Once,
    /// The same again, after the call and its question were shown.
    Again,
    /// Held, after the call was shown.
    Held(Hold),
}

/// A call that may run, on its way into `execute`. Only a person's press, a
/// relaxed read or `Approval::redeem` makes one.
///
/// It opens only after the targets were looked at again, so that this step
/// cannot be forgotten. The launcher runs it at once and never keeps one.
#[derive(Debug)]
pub struct UncheckedCall(ResolvedCall);

impl UncheckedCall {
    pub(crate) fn approved(call: ResolvedCall) -> Self {
        Self(call)
    }

    /// The person started it. A model's step never gets through here, and
    /// neither does a tool of an extension, which only models use.
    pub fn by_person(
        call: ResolvedCall,
        caller: &Caller,
        press: Press,
    ) -> Result<Self, ApprovalError> {
        if *caller != Caller::Person || call.operation.extension.is_some() {
            return Err(ApprovalError::Missing);
        }
        match (call.needs(), press) {
            (Needs::Press, _) | (Needs::SecondPress, Press::Again | Press::Held(_)) => {
                Ok(Self(call))
            }
            (Needs::SecondPress, Press::Once) => Err(ApprovalError::Missing),
            (Needs::Hold, Press::Held(hold)) if hold.is_complete() => Ok(Self(call)),
            (Needs::Hold, _) => Err(ApprovalError::HeldTooShort),
        }
    }

    /// A model's step that the person allowed for good by relaxing the rule for
    /// reading. `goes_to` is where the model is, or nothing if it runs here.
    pub fn by_relaxed_read(
        call: ResolvedCall,
        spec: &OperationSpec,
        goes_to: Option<&HostName>,
    ) -> Result<Self, ApprovalError> {
        let private = !spec.reads.is_empty() || !call.reads.is_empty();
        let allowed = call.risk == Risk::Read
            && spec.risk == Risk::Read
            && spec.ai == AiUse::Offered
            && call.operation.operation == spec.id
            && call.operation.extension.is_none()
            && call.confirm.is_none()
            && call.sends.is_empty()
            && !(private && goes_to.is_some());
        if allowed {
            Ok(Self(call))
        } else {
            Err(ApprovalError::Missing)
        }
    }

    /// What the guard goes by. Nothing for the call of another operation.
    pub(super) fn running(
        &self,
        operation: &OperationRef,
        trigger: Trigger,
    ) -> Option<ResolvedCall> {
        let mut call = self.0.clone();
        if trigger == Trigger::Typing {
            call.sends.clear();
        }
        (call.operation == *operation).then_some(call)
    }

    /// What to look at again. The facts stay hidden, because they have to come
    /// from the system and not from here.
    pub fn wanted(&self) -> impl Iterator<Item = (TargetKind, &str)> {
        self.0
            .targets
            .iter()
            .map(|target| (target.kind, target.id.as_str()))
    }

    /// Opens the call if every target is still what it was. A call without
    /// targets opens with `recheck(&[])`.
    pub fn recheck(self, now: &[Target]) -> Result<ResolvedCall, Problem> {
        let changes = compare(&self.0.targets, now);
        if changes.is_empty() {
            Ok(self.0)
        } else {
            Err(Problem::Changed { changes })
        }
    }
}
