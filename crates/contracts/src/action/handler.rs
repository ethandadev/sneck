use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::guard::Guard;
use super::{
    ActionSpec, Difference, Input, Operation, OperationRef, OperationSpec, ResolvedCall, State,
    Target, UncheckedCall, compare,
};
use crate::capability::{Answer, CapabilityError, Front, Missing, Platform};
use crate::clock::Clock;
use crate::names::{ActionId, ConversationId, FieldName, HandlerId, OperationId, ToolCallId};
use crate::outbound::Outbound;
use crate::problem::Problem;
use crate::random::{Chance, SecureRandom};
use crate::settings::{AnySetting, Reading, Setting, SettingsReader};
use crate::storage::Records;
use crate::task::{BoxFuture, Cancellation};
use crate::value::{TextRange, Value};
use crate::view::View;

/// The code of one operation. One value of it lives as long as the launcher, so
/// it can hold what is kept in memory only, such as the count of a coin.
pub trait Handler: Send + Sync {
    /// Works out exactly what would happen and changes nothing. An operation
    /// that has nothing to look up can keep this one. Its card says what the
    /// entry tells the model.
    fn prepare<'a>(
        &'a self,
        input: Input,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<ResolvedCall, Problem>> {
        let does = context.spec.ai_description.as_deref().unwrap_or_default();
        Box::pin(async move { Ok(context.call(input).does(does)) })
    }

    /// Looks at the targets again, opens the call with `recheck`, and does it.
    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>>;
}

/// Turns a function into a handler for an operation that only calculates.
pub fn calculate<F>(function: F) -> impl Handler
where
    F: Fn(&Input, &Context) -> Result<Outcome, Problem> + Send + Sync,
{
    struct Calculation<F>(F);

    impl<F> Handler for Calculation<F>
    where
        F: Fn(&Input, &Context) -> Result<Outcome, Problem> + Send + Sync,
    {
        fn execute<'a>(
            &'a self,
            call: UncheckedCall,
            context: &'a Context<'a>,
        ) -> BoxFuture<'a, Result<Outcome, Problem>> {
            Box::pin(async move { (self.0)(&call.recheck(&[])?.input, context) })
        }
    }

    Calculation(function)
}

/// Everything an operation may use besides its input.
pub struct Context<'a> {
    pub operation: &'a OperationRef,
    pub spec: &'a OperationSpec,
    guard: Guard<'a>,
    pub cancel: Cancellation,
}

impl<'a> Context<'a> {
    /// For `prepare`, as if a person pressed Enter with no app in front.
    pub fn new(operation: &'a Operation, services: &'a dyn Services) -> Self {
        let spec = operation.spec();
        Self {
            operation: operation.name(),
            spec,
            guard: Guard {
                services,
                spec,
                caller: Caller::Person,
                trigger: Trigger::Enter,
                front: Front::default(),
                running: None,
                waited: Mutex::default(),
            },
            cancel: Cancellation::default(),
        }
    }

    /// For somebody else, or for a key that is no Enter.
    #[must_use]
    pub fn started_by(mut self, caller: Caller, trigger: Trigger) -> Self {
        self.guard.caller = caller;
        self.guard.trigger = trigger;
        self
    }

    /// With what was in front when the launcher opened.
    #[must_use]
    pub fn in_front(mut self, front: Front) -> Self {
        self.guard.front = front;
        self
    }

    /// The same for `execute`. Once `recheck` has opened this one call, it may
    /// change the things it names, as far as its risk goes, and send to the
    /// places it names.
    #[must_use]
    pub fn to_execute(&self, call: &UncheckedCall) -> Self {
        Self {
            guard: Guard {
                services: self.guard.services,
                spec: self.spec,
                caller: call.caller().clone(),
                trigger: call.trigger(),
                front: self.guard.front.clone(),
                running: call.running(self.operation),
                waited: Mutex::default(),
            },
            cancel: self.cancel.clone(),
            ..*self
        }
    }

    pub fn caller(&self) -> &Caller {
        &self.guard.caller
    }

    pub fn trigger(&self) -> Trigger {
        self.guard.trigger
    }

    /// How long this step has waited so far for the person to pick something or to
    /// answer a question of the system, for the end of speech, or for the
    /// computer to wake. The guard sees that by the methods that were called and by
    /// `Permissions::state`, so no operation has to say it. The launcher takes this
    /// off the time that counts toward `timeout_ms`, and the person can end the
    /// wait at any time.
    pub fn waited(&self) -> Duration {
        self.guard.waited()
    }

    /// The app and the window that were in front when the launcher opened. This
    /// is something private, so `reads` has `apps`.
    pub fn front(&self) -> Answer<&Front> {
        self.guard.front()
    }

    /// The screen the launcher opened on, for drawing over it.
    pub fn launcher_screen(&self) -> u32 {
        self.guard.front.screen
    }

    /// One setting, such as the notes file, and what is wrong with it if the file
    /// has something else there. This needs `saved` in `reads`.
    pub fn setting<T>(&self, setting: &Setting<T>) -> Answer<Reading<T>>
    where
        Setting<T>: AnySetting,
        T: DeserializeOwned,
    {
        let Reading { value, problem } = self.guard.settings().read(setting)?;
        let value = serde_json::from_value(value.0).map_err(|error| {
            CapabilityError::failed(format!("{} cannot be read: {error}", setting.key))
        })?;
        Ok(Reading { value, problem })
    }

    /// A call of this operation with nothing filled in but its input. `check`
    /// refuses it for a card until it says what it does.
    pub fn call(&self, input: Input) -> ResolvedCall {
        ResolvedCall {
            operation: self.operation.clone(),
            risk: self.spec.risk,
            does: String::new(),
            confirm: None,
            input,
            tool_input: None,
            reads: Vec::new(),
            targets: Vec::new(),
            sends: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// Everything here is held to the entry in the catalog and to the call that
    /// runs. Whatever goes beyond them is refused with `CapabilityError::Blocked`.
    pub fn services(&self) -> &dyn Services {
        &self.guard
    }

    pub fn platform(&self) -> &dyn Platform {
        &self.guard
    }

    pub fn clock(&self) -> &dyn Clock {
        self.guard.services.clock()
    }
}

/// What the launcher gives to one call. A test replaces any part of it.
pub trait Services: Send + Sync {
    fn platform(&self) -> &dyn Platform;
    fn clock(&self) -> &dyn Clock;
    fn chance(&self) -> &dyn Chance;
    fn secure_random(&self) -> &dyn SecureRandom;

    fn outbound(&self) -> &dyn Outbound {
        &Missing
    }

    fn records(&self) -> &dyn Records {
        &Missing
    }

    fn settings(&self) -> &dyn SettingsReader {
        &Missing
    }

    /// Shows something before the operation has ended.
    fn screen(&self) -> &dyn ScreenSink {
        &Missing
    }
}

/// Where a running operation shows what it has so far.
pub trait ScreenSink: Send + Sync {
    /// Replaces what the operation showed before. The launcher sends only the
    /// difference to the interface.
    fn show(&self, screen: Screen);
}

/// The AI has no screen, so there is nobody to show it to.
impl ScreenSink for Missing {
    fn show(&self, _screen: Screen) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    Person,
    /// A model's step. Nothing of the person's own state may change through it,
    /// such as the count of a coin or the places for the weather, unless its call
    /// says so. What was downloaded, such as rates, is nobody's state, so it may
    /// be kept for the next time.
    Assistant {
        conversation: ConversationId,
        tool_call: ToolCallId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// The text is still changing. Nothing goes online.
    Typing,
    /// Enter, a button, a key or an approved step.
    Enter,
}

/// How it went.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outcome {
    pub output: Output,
    /// One plain sentence, such as "Deleted 3 items".
    pub message: Option<String>,
    /// What to draw. Without it the launcher draws the output, with Copy and
    /// Paste for a text. If a button in a screen started this, it takes the place
    /// of that screen.
    pub screen: Option<Screen>,
    pub undo: Option<Undo>,
}

/// How to take back what an operation did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undo {
    pub call: Invocation,
    /// What the operation left behind, as the methods that did it returned it.
    /// Empty if the call makes sure by itself that nothing newer gets lost, as
    /// `Files::cut_end` does.
    pub left: Vec<Target>,
}

impl Undo {
    /// The launcher asks this with what `prepare` found for `call`, before it
    /// runs. If anything differs from what was left behind, the undo stops,
    /// because it would throw away what came after. More targets are fine.
    pub fn still_fits(&self, call: &ResolvedCall) -> Result<(), Problem> {
        let mut changes = compare(&self.left, &call.targets);
        changes.retain(|change| change.what != Difference::New);
        match changes.is_empty() {
            true => Ok(()),
            false => Err(Problem::Changed { changes }),
        }
    }
}

impl Outcome {
    pub fn text(text: impl Into<String>) -> Self {
        let mut outcome = Self::default();
        outcome.output.text = Some(text.into());
        outcome
    }

    pub fn message(message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn value(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.output.values.insert(name.to_owned(), value.into());
        self
    }

    #[must_use]
    pub fn screen(mut self, screen: Screen) -> Self {
        self.screen = Some(screen);
        self
    }
}

/// What the AI gets back and what Copy and Paste use.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Output {
    pub text: Option<String>,
    pub values: BTreeMap<String, Value>,
}

/// A view and what its parts run. The interface gets only the view and names a
/// handler, so it cannot make up a call.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Screen {
    pub view: View,
    pub calls: BTreeMap<HandlerId, ScreenCall>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreenCall {
    pub call: Invocation,
    pub takes: Takes,
    /// One sentence for the person, which `Effect` passes on. It is no part of
    /// the id, so a button stays the same one when its words change.
    #[serde(skip)]
    pub does: String,
}

/// What a call takes from the event that starts it.
///
/// An alert with a question has its answer as the value of its event. With
/// `Nothing` a yes starts the call and a no starts nothing. With `Value` both
/// start it, and the input becomes a flag with the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Takes {
    Nothing,
    /// The value of the event becomes this input.
    Value(FieldName),
    /// Each field of the form becomes the input of the same name.
    Form,
}

impl Screen {
    /// Remembers a call and returns the handler that runs it. The same call
    /// always gets the same id, also when the screen is drawn again. `does` says
    /// what this button or key does, such as "Flips the coin again". Within one
    /// screen the same call has the same sentence.
    pub fn on(&mut self, call: Invocation, takes: Takes, does: impl Into<String>) -> HandlerId {
        let does = does.into();
        debug_assert!(!does.trim().is_empty(), "a button without a sentence");
        let call = ScreenCall { call, takes, does };
        let id = call.id();
        if let Some(before) = self.calls.insert(id.clone(), call) {
            let now = &self.calls[&id].does;
            debug_assert_eq!(before.does, *now, "one call with two sentences");
        }
        id
    }
}

impl ScreenCall {
    fn id(&self) -> HandlerId {
        let hash = crate::canonical::hash("sneck screen call 1", self);
        HandlerId::from_hash(&hash)
    }
}

/// An operation with its input, not yet prepared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Invocation {
    pub operation: OperationRef,
    pub input: Input,
}

/// Reads what is typed into the main search and answers with a call if it is
/// meant for this action, such as "todo buy milk". It runs on every key for
/// every action, so it only looks at the text.
pub type Recognize = Box<dyn Fn(&str) -> Option<Typed> + Send + Sync>;

/// What an action made of the typed text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    pub operation: OperationId,
    pub input: Input,
    /// Which part of the text became which input, so that the search can mark
    /// what would leave.
    pub words: BTreeMap<FieldName, TextRange>,
}

/// Runs once when the launcher starts, for work that a crash or a quit left
/// half done. It gets the services without a guard, because nobody asked for
/// an operation.
pub type AtStart = for<'a> fn(&'a dyn Services) -> BoxFuture<'a, Result<(), Problem>>;

/// The code of one action. Each file in `crates/actions/src` returns one, and
/// the registry joins it with the entry of the same id in the catalog.
pub struct ActionHandlers {
    pub action: ActionId,
    pub operations: BTreeMap<OperationId, Box<dyn Handler>>,
    pub typed: Option<Recognize>,
    pub at_start: Option<AtStart>,
}

impl ActionHandlers {
    pub fn new(action: &'static str) -> Self {
        Self {
            action: ActionId::fixed(action),
            operations: BTreeMap::new(),
            typed: None,
            at_start: None,
        }
    }

    #[must_use]
    pub fn on(mut self, operation: &'static str, handler: impl Handler + 'static) -> Self {
        self.operations
            .insert(OperationId::fixed(operation), Box::new(handler));
        self
    }

    #[must_use]
    pub fn typed(
        mut self,
        recognize: impl Fn(&str) -> Option<Typed> + Send + Sync + 'static,
    ) -> Self {
        self.typed = Some(Box::new(recognize));
        self
    }

    #[must_use]
    pub fn at_start(mut self, run: AtStart) -> Self {
        self.at_start = Some(run);
        self
    }

    /// Everything that does not match the catalog entry.
    pub fn faults(&self, spec: &ActionSpec) -> Vec<String> {
        let mut faults = Vec::new();
        if self.action != spec.id {
            faults.push(format!("{} was joined with {}", self.action, spec.id));
        }
        for operation in &spec.operations {
            let has_code = self.operations.contains_key(&operation.id);
            if operation.state == State::Ready && !has_code {
                faults.push(format!(
                    "{}: {} is ready but has no code",
                    spec.id, operation.id
                ));
            }
        }
        for id in self.operations.keys() {
            if spec.operation(id).is_none() {
                faults.push(format!("{}: {id} is not in the catalog", spec.id));
            }
        }
        faults
    }
}
