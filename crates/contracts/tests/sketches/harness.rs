//! The smallest launcher that can run one operation, on a system made of
//! scripted answers.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context as TaskContext, Poll, Waker};
use std::time::Duration;

use sneck_contracts::action::{
    ActionHandlers, ActionSpec, Caller, CheckedCall, Context, Input, Operation, Outcome,
    ResolvedCall, Screen, ScreenSink, Services, Trigger, UncheckedCall, Undo,
};
use sneck_contracts::approval::{
    Answered, Approval, ApprovalChoice, ApprovalQuestion, HOLD, PendingApproval, Press,
};
use sneck_contracts::capability::{
    Answer, Appearance, Apps, Clipboard, FileManager, Files, Lock, Missing, Overlays, Paste,
    Platform, Region, RegionDetails, Trash,
};
use sneck_contracts::clock::{Clock, Moment};
use sneck_contracts::names::{ApprovalId, ConversationId, OperationId, RecordId, ToolCallId};
use sneck_contracts::outbound::Outbound;
use sneck_contracts::problem::Problem;
use sneck_contracts::random::{Chance, RandomError, SecureRandom};
use sneck_contracts::settings::{AnySetting, Document, Reading, SettingsReader};
use sneck_contracts::storage::{Collection, Record, RecordChange, Records, StoreError, Stored};
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;
use sneck_contracts::value::{Json, Timestamp};

/// Nothing here ever waits for real, so asking again at once is fine.
pub fn wait_for<T>(mut future: BoxFuture<'_, T>) -> T {
    let mut task = TaskContext::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut task) {
            return value;
        }
    }
}

/// Reads an entry the way the registry does and checks it against the code.
pub fn entry(catalog: &str, handlers: &ActionHandlers) -> ActionSpec {
    let spec: ActionSpec = toml::from_str(catalog).expect("the entry is valid TOML");
    assert_eq!(spec.faults(), Vec::<String>::new());
    assert_eq!(handlers.faults(&spec), Vec::<String>::new());
    spec
}

/// One operation, ready to run.
pub struct Bench<'a> {
    handlers: &'a ActionHandlers,
    operation: Operation,
}

impl<'a> Bench<'a> {
    pub fn new(spec: &ActionSpec, handlers: &'a ActionHandlers, operation: &'static str) -> Self {
        let operation = Operation::of(spec, &OperationId::fixed(operation));
        Self {
            handlers,
            operation: operation.expect("the operation exists"),
        }
    }

    pub fn context<'b>(&'b self, services: &'b dyn Services) -> Context<'b> {
        Context::new(&self.operation, services)
    }

    /// Checks the input, resolves the call and checks that too.
    pub fn prepare(&self, input: Input, context: &Context) -> Result<CheckedCall, Problem> {
        let input = self.operation.spec().accept(input)?;
        let handler = &self.handlers.operations[&self.operation.name().operation];
        let call = wait_for(handler.prepare(input, context))?;
        Ok(self.check(call, context).unwrap())
    }

    pub fn check(&self, call: ResolvedCall, context: &Context) -> Result<CheckedCall, String> {
        self.operation
            .check(context.caller(), context.trigger(), call)
    }

    /// Runs a call after everything that has to come before: what the person
    /// presses, or a yes to a step of a model.
    pub fn execute(&self, call: CheckedCall, context: &Context) -> Result<Outcome, Problem> {
        let allowed = if *call.caller() == Caller::Person {
            UncheckedCall::by_person(call, whole_hold(), Some(after(1))).unwrap()
        } else {
            let yes = yes(card(&call).answer(ApprovalChoice::RunAndSend, whole_hold()));
            yes.redeem(call, after(10)).unwrap().call
        };
        self.start(allowed, context)
    }

    pub fn start(&self, call: UncheckedCall, context: &Context) -> Result<Outcome, Problem> {
        let handler = &self.handlers.operations[&self.operation.name().operation];
        let context = context.to_execute(&call);
        wait_for(handler.execute(call, &context))
    }

    pub fn run(&self, input: Input, context: &Context) -> Result<Outcome, Problem> {
        let call = self.prepare(input, context)?;
        self.execute(call, context)
    }

    /// Undoes something the way the launcher does.
    pub fn undo(&self, undo: &Undo, context: &Context) -> Result<Outcome, Problem> {
        assert_eq!(undo.call.operation, *self.operation.name());
        let call = self.prepare(undo.call.input.clone(), context)?;
        undo.still_fits(&call)?;
        self.execute(call, context)
    }

    /// What happens on each key while the person types.
    pub fn type_in(&self, input: Input, context: Context) -> Result<Outcome, Problem> {
        assert!(self.operation.spec().as_you_type);
        self.run(input, &context.started_by(Caller::Person, Trigger::Typing))
    }
}

/// So many seconds after the card was made.
pub fn after(seconds: u64) -> Moment {
    Moment {
        now: Timestamp(1_000_000 + seconds as i64 * 1000),
        elapsed: Duration::from_secs(50 + seconds),
    }
}

/// Long after everything was shown, and long enough for everything.
pub fn whole_hold() -> Press {
    let began = after(5);
    Press::new(began).released(Moment {
        elapsed: began.elapsed + HOLD,
        ..began
    })
}

/// A step of a model.
pub fn model() -> Caller {
    Caller::Assistant {
        conversation: ConversationId::fixed("chat"),
        tool_call: ToolCallId::fixed("one"),
    }
}

/// The approval in an answer that has to be a yes.
pub fn yes<E: std::fmt::Debug>(answer: Result<Answered, E>) -> Approval {
    match answer {
        Ok(Answered::Run(approval)) => approval,
        other => panic!("{other:?}"),
    }
}

/// What a card for a local model asks, with all four answers.
pub fn question() -> ApprovalQuestion {
    ApprovalQuestion {
        asked: "Do it".to_owned(),
        model: "A local model".to_owned(),
        earlier: Vec::new(),
        step: 1,
        title: "Do it".to_owned(),
        result_goes_to: None,
        choices: vec![
            ApprovalChoice::RunAndShow,
            ApprovalChoice::RunAndSend,
            ApprovalChoice::Skip,
            ApprovalChoice::Stop,
        ],
    }
}

/// That card, on the screen.
pub fn card(call: &CheckedCall) -> PendingApproval {
    card_with(question(), call)
}

pub fn card_with(question: ApprovalQuestion, call: &CheckedCall) -> PendingApproval {
    let id = ApprovalId::fixed("card");
    let mut card = PendingApproval::new(id, question, call, after(0)).unwrap();
    card.shown(after(1));
    card
}

/// The parts of a system that a sketch uses. The others answer `Unsupported`.
pub struct Fake {
    pub system: System,
    pub appearance: Box<dyn Appearance>,
    pub apps: Box<dyn Apps>,
    pub clipboard: Box<dyn Clipboard>,
    pub file_manager: Box<dyn FileManager>,
    pub files: Box<dyn Files>,
    pub lock: Box<dyn Lock>,
    pub overlays: Box<dyn Overlays>,
    pub paste: Box<dyn Paste>,
    pub region: Box<dyn Region>,
    pub trash: Box<dyn Trash>,
    pub outbound: Box<dyn Outbound>,
    pub clock: FakeClock,
    pub outcomes: Mutex<Vec<u32>>,
    pub records: FakeRecords,
    pub settings: FakeSettings,
    pub shown: FakeScreen,
}

impl Fake {
    pub fn on(system: System) -> Self {
        Self {
            system,
            appearance: Box::new(Missing),
            apps: Box::new(Missing),
            clipboard: Box::new(Missing),
            file_manager: Box::new(Missing),
            files: Box::new(Missing),
            lock: Box::new(Missing),
            overlays: Box::new(Missing),
            paste: Box::new(Missing),
            region: Box::new(Missing),
            trash: Box::new(Missing),
            outbound: Box::new(Missing),
            clock: FakeClock::default(),
            outcomes: Mutex::default(),
            records: FakeRecords::default(),
            settings: FakeSettings::default(),
            shown: FakeScreen::default(),
        }
    }
}

impl Services for Fake {
    fn platform(&self) -> &dyn Platform {
        self
    }

    fn clock(&self) -> &dyn Clock {
        &self.clock
    }

    fn chance(&self) -> &dyn Chance {
        self
    }

    fn secure_random(&self) -> &dyn SecureRandom {
        self
    }

    fn outbound(&self) -> &dyn Outbound {
        &*self.outbound
    }

    fn records(&self) -> &dyn Records {
        &self.records
    }

    fn settings(&self) -> &dyn SettingsReader {
        &self.settings
    }

    fn screen(&self) -> &dyn ScreenSink {
        &self.shown
    }
}

impl Platform for Fake {
    fn system(&self) -> System {
        self.system
    }

    fn version(&self) -> (u32, u32) {
        (26, 5)
    }

    fn appearance(&self) -> &dyn Appearance {
        &*self.appearance
    }

    fn apps(&self) -> &dyn Apps {
        &*self.apps
    }

    fn clipboard(&self) -> &dyn Clipboard {
        &*self.clipboard
    }

    fn file_manager(&self) -> &dyn FileManager {
        &*self.file_manager
    }

    fn files(&self) -> &dyn Files {
        &*self.files
    }

    fn lock(&self) -> &dyn Lock {
        &*self.lock
    }

    fn overlays(&self) -> &dyn Overlays {
        &*self.overlays
    }

    fn paste(&self) -> &dyn Paste {
        &*self.paste
    }

    fn region(&self) -> &dyn Region {
        &*self.region
    }

    fn trash(&self) -> &dyn Trash {
        &*self.trash
    }
}

pub struct FakeRegion(pub RegionDetails);

impl Region for FakeRegion {
    fn details(&self) -> Answer<RegionDetails> {
        Ok(self.0.clone())
    }
}

/// Gives the outcomes a test asked for, one after another.
impl Chance for Fake {
    fn pick(&self, count: NonZeroU32) -> u32 {
        let outcome = self.outcomes.lock().unwrap().remove(0);
        assert!(outcome < count.get());
        outcome
    }
}

/// No sketch needs a secret, so asking for one is a mistake.
impl SecureRandom for Fake {
    fn fill(&self, _bytes: &mut [u8]) -> Result<(), RandomError> {
        Err(RandomError)
    }
}

/// Stands still except while something waits, and moves `step` milliseconds
/// each time somebody looks.
#[derive(Default)]
pub struct FakeClock {
    pub now: AtomicU64,
    pub step: u64,
}

impl FakeClock {
    fn read(&self) -> u64 {
        self.now.fetch_add(self.step, Ordering::Relaxed)
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp(self.read() as i64)
    }

    fn elapsed(&self) -> Duration {
        Duration::from_millis(self.read())
    }

    fn boot(&self) -> String {
        "the first start".to_owned()
    }

    fn time_zone(&self) -> String {
        "Europe/Lisbon".to_owned()
    }

    fn wait(&self, time: Duration) -> BoxFuture<'_, ()> {
        self.now
            .fetch_add(time.as_millis() as u64, Ordering::Relaxed);
        Box::pin(std::future::ready(()))
    }
}

#[derive(Default)]
pub struct FakeSettings(pub Document);

impl SettingsReader for FakeSettings {
    fn read(&self, setting: &dyn AnySetting) -> Answer<Reading<Json>> {
        Ok(setting.read(&self.0))
    }
}

#[derive(Default)]
pub struct FakeScreen(pub Mutex<Vec<Screen>>);

impl ScreenSink for FakeScreen {
    fn show(&self, screen: Screen) {
        self.0.lock().unwrap().push(screen);
    }
}

#[derive(Default)]
pub struct FakeRecords(pub Mutex<BTreeMap<(Collection, RecordId), Record>>);

fn ready<'a, T: Send + 'a>(value: T) -> Stored<'a, T> {
    Box::pin(std::future::ready(Ok(value)))
}

impl Records for FakeRecords {
    fn get<'a>(&'a self, collection: Collection, id: &'a RecordId) -> Stored<'a, Option<Record>> {
        ready(
            self.0
                .lock()
                .unwrap()
                .get(&(collection, id.clone()))
                .cloned(),
        )
    }

    fn list(&self, collection: Collection) -> Stored<'_, Vec<Record>> {
        let records = self.0.lock().unwrap();
        let found = records.iter().filter(|(key, _)| key.0 == collection);
        ready(found.map(|(_, record)| record.clone()).collect())
    }

    fn change(&self, changes: Vec<RecordChange>) -> Stored<'_, Vec<u64>> {
        let mut records = self.0.lock().unwrap();
        let mut next = records.clone();
        let mut versions = Vec::new();
        for change in changes {
            let key = (change.collection, change.id.clone());
            let version = next.get(&key).map_or(0, |record| record.version);
            if change.expected.is_some_and(|expected| expected != version) {
                return Box::pin(std::future::ready(Err(StoreError::Outdated)));
            }
            let Some(body) = change.body else {
                next.remove(&key);
                versions.push(0);
                continue;
            };
            versions.push(version + 1);
            let record = Record {
                id: change.id,
                version: version + 1,
                changed_at: Timestamp(0),
                stamp: None,
                body,
            };
            next.insert(key, record);
        }
        *records = next;
        ready(versions)
    }
}
