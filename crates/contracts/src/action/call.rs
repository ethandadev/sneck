use std::ops::Deref;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::guard::Running;
use super::operation::reach;
use super::{
    AiUse, Caller, Input, LinkKind, Operation, OperationRef, Reach, ReadSource, Risk, Target,
    TargetKind, Trigger, compare,
};
use crate::approval::{ApprovalError, Press};
use crate::clock::Moment;
use crate::names::{Destination, FieldName};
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
    /// The inputs whose words go there, exactly as they stand in the call: all
    /// that the entry lists for this place and that are filled in. Empty if
    /// nothing typed goes there.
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
    /// allows, for example when today's rates are already here. Only a file that
    /// it opens can take it farther, if that file stands for something else.
    pub fn reach(&self) -> Reach {
        if self.operation.extension.is_some() {
            return Reach::Unseen;
        }
        let opens = self.targets.iter().map(|target| match target.kind {
            TargetKind::Link => LinkKind::of(&target.id).map_or(Reach::Unseen, LinkKind::reach),
            _ if target.opens_a_stand_in() => Reach::Unseen,
            _ => Reach::None,
        });
        opens.fold(reach(self.risk, !self.sends.is_empty()), Reach::max)
    }

    pub fn needs(&self) -> Needs {
        match (self.risk, &self.confirm) {
            (Risk::Destroy, _) => Needs::Hold,
            (_, Some(_)) => Needs::SecondPress,
            (_, None) => Needs::Press,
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

/// A resolved call that stays within its catalog entry. Only `Operation::check`
/// makes one, and everything that shows or runs a call takes this type, so the
/// check cannot be left out. It reads like a `ResolvedCall`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedCall {
    call: ResolvedCall,
    /// Whom it was checked for. A call for a person is not one for a model.
    caller: Caller,
    trigger: Trigger,
}

impl CheckedCall {
    pub(super) fn new(call: ResolvedCall, caller: Caller, trigger: Trigger) -> Self {
        Self {
            call,
            caller,
            trigger,
        }
    }

    pub fn caller(&self) -> &Caller {
        &self.caller
    }

    pub fn trigger(&self) -> Trigger {
        self.trigger
    }
}

impl Deref for CheckedCall {
    type Target = ResolvedCall;

    fn deref(&self) -> &ResolvedCall {
        &self.call
    }
}

/// A call that may run, on its way into `execute`. Only a person's press, a
/// relaxed read or `Approval::redeem` makes one.
///
/// It opens only after the targets were looked at again, so that this step
/// cannot be forgotten. The `Context` that comes with it lets nothing be
/// changed, shown or sent before that. The launcher runs it at once and never
/// keeps one.
#[derive(Debug)]
pub struct UncheckedCall {
    call: CheckedCall,
    /// Shared with the guard.
    opened: Arc<AtomicBool>,
}

impl UncheckedCall {
    pub(crate) fn approved(call: CheckedCall) -> Self {
        Self {
            call,
            opened: Arc::default(),
        }
    }

    /// The person started it. A model's step never gets through here, and
    /// neither does a tool of an extension, which only models use.
    ///
    /// `shown` is when the call appeared with what it asks for, or nothing if it
    /// was not shown. A press that was already down then is no answer to it.
    pub fn by_person(
        call: CheckedCall,
        press: Press,
        shown: Option<Moment>,
    ) -> Result<Self, ApprovalError> {
        if call.caller != Caller::Person || call.operation.extension.is_some() {
            return Err(ApprovalError::Missing);
        }
        let needs = call.needs();
        if needs != Needs::Press {
            let shown = shown.ok_or(ApprovalError::Missing)?;
            if !press.answers(shown, Duration::ZERO) {
                return Err(ApprovalError::TooEarly);
            }
        }
        if needs == Needs::Hold && !press.is_full_hold() {
            return Err(ApprovalError::HeldTooShort);
        }
        Ok(Self::approved(call))
    }

    /// A model's step that the person allowed for good by relaxing the rule for
    /// reading. `goes_to` is where the model is, as in
    /// `ApprovalQuestion::result_goes_to`.
    pub fn by_relaxed_read(
        call: CheckedCall,
        operation: &Operation,
        goes_to: Option<&Destination>,
    ) -> Result<Self, ApprovalError> {
        let spec = operation.spec();
        let allowed = call.operation == *operation.name()
            && call.caller != Caller::Person
            && spec.risk == Risk::Read
            && spec.ai == AiUse::Offered
            && call.reach() == Reach::Here
            && call.confirm.is_none()
            && (spec.reads.is_empty() || goes_to.is_none());
        if allowed {
            Ok(Self::approved(call))
        } else {
            Err(ApprovalError::Missing)
        }
    }

    /// What the guard goes by. Nothing for the call of another operation.
    pub(super) fn running(&self, operation: &OperationRef) -> Option<Running> {
        (self.call.operation == *operation).then(|| Running {
            call: self.call.clone(),
            opened: Arc::clone(&self.opened),
            made: Mutex::default(),
        })
    }

    pub fn caller(&self) -> &Caller {
        self.call.caller()
    }

    pub fn trigger(&self) -> Trigger {
        self.call.trigger()
    }

    /// What to look at again. The facts stay hidden, because they have to come
    /// from the system and not from here.
    pub fn wanted(&self) -> impl Iterator<Item = (TargetKind, &str)> {
        self.call
            .targets
            .iter()
            .map(|target| (target.kind, target.id.as_str()))
    }

    /// Opens the call if every target is still what it was. A call without
    /// targets opens with `recheck(&[])`.
    pub fn recheck(self, now: &[Target]) -> Result<ResolvedCall, Problem> {
        let changes = compare(&self.call.targets, now);
        if changes.is_empty() {
            self.opened.store(true, Ordering::Release);
            Ok(self.call.call)
        } else {
            Err(Problem::Changed { changes })
        }
    }
}
