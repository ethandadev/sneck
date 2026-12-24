//! What each method of the guard needs, written down a second time, so that a
//! wrong word in one line of `action/guard.rs` does not go unnoticed.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use sneck_contracts::action::{
    ActionSpec, AiUse, Caller, Context, Input, LinkKind, Operation, Reach, ReadSource,
    ResolvedCall, Risk, Screen, SendsHost, SendsTo, Services, Target, TargetKind, Trigger,
    UncheckedCall, compare,
};
use sneck_contracts::approval::{ApprovalChoice, ApprovalError};
use sneck_contracts::capability::{
    Answer, AppInfo, AwakeRequest, Bitmap, CapabilityError, ClipboardContents, CopyPrivacy,
    DateOrder, Drive, FileInfo, FileKind, Files, Front, FullScreen, HotkeyId, IndexQuery, KeyCombo,
    Later, MayAsk, Measures, Notification, OpenTarget, OverFullScreen, OverlayMotion,
    OverlayRequest, Platform, ProcessInfo, Rect, RegionDetails, RunningApp, Secret, SecretName,
    SessionEnd, SpeechRequest, StopHow, Themes, Trash, Weekday, WindowInfo,
};
use sneck_contracts::names::{
    ActionId, AppId, CallHash, Destination, DeviceName, ExtensionId, HostName, OperationId,
    RecordId,
};
use sneck_contracts::outbound::OutboundRequest;
use sneck_contracts::problem::Problem;
use sneck_contracts::settings::{Document, NOTES_FILE};
use sneck_contracts::storage::{Collection, Record, RecordChange, Stored};
use sneck_contracts::system::{Permission, System};
use sneck_contracts::value::{Json, Timestamp};

use crate::harness::{Fake, FakeRegion, after, card, model, wait_for, whole_hold, yes};

#[derive(Debug, Clone)]
enum Need {
    Nothing,
    /// The entry declares the source, and the running call notes it.
    Reads(ReadSource),
    /// Also a person who pressed something, and a call that was looked at again.
    Interrupts(ReadSource),
    /// The same for the selection, but a person who pressed Enter gets it in
    /// `prepare` too.
    Copies,
    /// Any call that was looked at again.
    Shows,
    /// The same, but only if a person started it or if it may change something.
    Keeps,
    /// At least this risk, and a call that names all of this.
    Acts(Risk, Vec<Thing>),
    Launcher,
}

/// How a call has to name something.
#[derive(Debug, Clone)]
enum Thing {
    Exact(Target),
    /// The facts do not matter.
    Id(Target),
    /// The same, but it says that the call opens it.
    Opens(Target),
    /// Anything of this kind will do.
    Kind(TargetKind),
}

impl Thing {
    fn fits(&self, found: &Target) -> bool {
        match self {
            Self::Exact(target) => found == target,
            Self::Id(target) => (found.kind, &found.id) == (target.kind, &target.id),
            Self::Opens(target) => {
                let says_so = found.facts.get("opens") == Some(&true.into());
                Self::Id(target.clone()).fits(found) && says_so
            }
            Self::Kind(kind) => found.kind == *kind,
        }
    }

    /// The target of a call that names it. A destroying call needs a fact.
    fn target(&self) -> Target {
        let target = match self {
            Self::Exact(target) | Self::Id(target) => target.clone(),
            Self::Opens(target) => target.clone().opened().fact("seen", 1_u32),
            Self::Kind(kind) => Target::new(*kind, "this", "This one"),
        };
        match target.facts.is_empty() {
            true => target.fact("seen", 1_u32),
            false => target,
        }
    }
}

fn changes(things: impl Into<Vec<Thing>>) -> Need {
    Acts(Risk::Change, things.into())
}

fn destroys(things: impl Into<Vec<Thing>>) -> Need {
    Acts(Risk::Destroy, things.into())
}

use Need::{Acts, Copies, Interrupts, Keeps, Launcher, Nothing, Reads, Shows};
use ReadSource as From;
use Thing::{Exact, Id, Kind, Opens};

/// Whether the guard let the call through to a system that can do nothing.
trait Verdict {
    fn passed(self) -> bool;
}

impl<T> Verdict for Answer<T> {
    fn passed(self) -> bool {
        match self.map(drop).unwrap_err() {
            CapabilityError::Unsupported(_) => true,
            CapabilityError::Blocked(_) => false,
            other => panic!("{other:?}"),
        }
    }
}

impl<T> Verdict for Later<'_, T> {
    fn passed(self) -> bool {
        wait_for(self).passed()
    }
}

/// One of everything that a method takes.
pub struct Things {
    app: AppInfo,
    running: RunningApp,
    process: ProcessInfo,
    device: DeviceName,
    drive: Drive,
    pub file: FileInfo,
    pub front: Front,
    window: WindowInfo,
    bitmap: Bitmap,
    keys: KeyCombo,
    record: RecordId,
    link: OpenTarget,
    path: OpenTarget,
    pub themes: Themes,
}

const LINK: &str = "mailto:ann@example.com";
const PATH: &str = "/tmp/a.txt";
pub const NEW: &str = "/tmp/new.txt";
const RECT: Rect = Rect {
    x: 0,
    y: 0,
    width: 1,
    height: 1,
};

pub fn things() -> Things {
    let app = AppInfo {
        id: AppId::fixed("com.example.notes"),
        name: "Notes".to_owned(),
        path: None,
    };
    let running = RunningApp {
        app: app.clone(),
        process: 7,
        started_at: Timestamp(1),
        elevated: false,
    };
    Things {
        app,
        process: ProcessInfo {
            id: 7,
            started_at: Timestamp(1),
            name: "notes".to_owned(),
            path: None,
            protected: false,
        },
        device: DeviceName::fixed("speaker"),
        drive: Drive {
            id: DeviceName::fixed("disk4"),
            name: "Stick".to_owned(),
            volumes: Vec::new(),
            may_be_internal: false,
        },
        file: FileInfo {
            path: PATH.to_owned(),
            name: "a.txt".to_owned(),
            kind: FileKind::File,
            id: None,
            links: 1,
            leads_to: None,
            package: false,
            bytes: 1,
            disk_bytes: 1,
            changed_at: Timestamp(1),
            cloud_only: false,
        },
        front: Front {
            app: Some(running.clone()),
            ..Front::default()
        },
        window: WindowInfo {
            id: 1,
            app: running.clone(),
            title: None,
            frame: RECT,
            screen: 1,
            full_screen: FullScreen::No,
        },
        running,
        bitmap: Bitmap {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        },
        keys: KeyCombo {
            held: BTreeSet::new(),
            key: "f5".to_owned(),
        },
        record: RecordId::fixed("r1"),
        link: OpenTarget::Link(LINK.to_owned()),
        path: OpenTarget::Path(PATH.to_owned()),
        themes: Themes {
            apps: None,
            system: None,
        },
    }
}

impl Things {
    fn device(&self) -> Thing {
        Id(Target::new(TargetKind::Device, self.device.as_str(), ""))
    }

    fn file(&self) -> Thing {
        Exact(self.file.target())
    }
}

fn link() -> Thing {
    Id(Target::new(TargetKind::Link, LINK, LINK))
}

fn file_at(path: &str) -> Target {
    Target::new(TargetKind::File, path, path)
}

fn path(path: &str) -> Thing {
    Id(file_at(path))
}

fn overlay() -> OverlayRequest {
    OverlayRequest {
        drawing: "parade".to_owned(),
        screen: 1,
        length_ms: 1,
        motion: OverlayMotion::Smooth,
        crosses: None,
        over_full_screen: OverFullScreen::Hides,
    }
}

fn notification() -> Notification {
    Notification {
        id: RecordId::fixed("r1"),
        title: "Tea".to_owned(),
        text: String::new(),
        sound: false,
        buttons: Vec::new(),
        stays: false,
    }
}

fn query(contents: bool) -> IndexQuery {
    IndexQuery {
        text: "tea".to_owned(),
        folders: Vec::new(),
        contents,
        most: 1,
    }
}

type Attempt = fn(&dyn Platform, &Things) -> bool;

macro_rules! methods {
    (|$t:ident| $($part:ident.$method:ident($($given:expr),*) = $need:expr;)*) => {
        [$((
            concat!(stringify!($part), ".", stringify!($method)),
            (|$t| {
                let _: &Things = $t;
                $need
            }) as fn(&Things) -> Need,
            (|platform, $t| {
                let _: &Things = $t;
                platform.$part().$method($($given),*).passed()
            }) as Attempt,
        )),*]
    };
}

#[rustfmt::skip]
fn methods() -> impl IntoIterator<Item = (&'static str, fn(&Things) -> Need, Attempt)> {
    methods! { |t|
        appearance.look() = Nothing;
        appearance.watch(Box::new(drop)) = Launcher;
        appearance.themes() = Nothing;
        appearance.set_themes(t.themes) = changes([Id(t.themes.target())]);
        apps.installed() = Reads(From::Apps);
        apps.running() = Reads(From::Apps);
        apps.launch(&t.app.id) = changes([Id(t.app.target())]);
        apps.open(&t.link, None) = changes([link()]);
        apps.open(&t.path, None) = changes([Opens(file_at(PATH))]);
        apps.open(&t.path, Some(&t.app.id)) = changes([Opens(file_at(PATH)), Id(t.app.target())]);
        apps.usual_for(&t.path) = Reads(From::Apps);
        apps.that_open(&t.path) = Reads(From::Apps);
        apps.quit(&t.running) = changes([Exact(t.running.target())]);
        apps.processes(&t.running) = Reads(From::Apps);
        apps.force_quit(&t.running) = destroys([Exact(t.running.target())]);
        apps.icon(&t.app.id, 16) = Nothing;
        audio_output.current() = Reads(From::Computer);
        audio_output.set_volume(&t.device, 5) = changes([t.device()]);
        audio_output.set_muted(&t.device, true) = changes([t.device()]);
        clipboard.change() = Nothing;
        clipboard.read(MayAsk::No) = Reads(From::Clipboard);
        clipboard.read(MayAsk::Yes) = Interrupts(From::Clipboard);
        clipboard.write(ClipboardContents::default(), CopyPrivacy::Secret) = changes([Kind(TargetKind::Clipboard)]);
        computer.details() = Reads(From::Computer);
        drives.external() = Reads(From::Computer);
        drives.eject(&t.drive) = changes([Exact(t.drive.target())]);
        file_manager.front_folder(&t.front, MayAsk::No) = Reads(From::FileNames);
        file_manager.front_folder(&t.front, MayAsk::Yes) = Interrupts(From::FileNames);
        file_manager.desktop() = Reads(From::FileNames);
        file_manager.selected_files(&t.front, MayAsk::No) = Reads(From::FileNames);
        file_manager.selected_files(&t.front, MayAsk::Yes) = Interrupts(From::FileNames);
        file_manager.reveal(PATH) = changes([path(PATH)]);
        file_manager.restart() = destroys([Kind(TargetKind::App)]);
        files.info(PATH) = Reads(From::FileNames);
        files.list("/tmp") = Reads(From::FileNames);
        files.read(&t.file, 0, 1) = Reads(From::Files);
        files.create(NEW, b"") = changes([path(NEW)]);
        files.append(&t.file, b"") = changes([t.file()]);
        files.cut_end(&t.file, b"") = changes([t.file()]);
        files.rename(&t.file, "b.txt") = changes([Exact(t.file.target().renamed("b.txt"))]);
        hotkeys.register(&t.keys, Box::new(|| ())) = Launcher;
        hotkeys.unregister(HotkeyId(1)) = Launcher;
        lock.lock() = changes([Kind(TargetKind::Computer)]);
        lock.state() = Nothing;
        login_item.state() = Nothing;
        login_item.set(true) = Launcher;
        microphone.defaults() = Reads(From::Computer);
        microphone.set_volume(&t.device, 5) = changes([t.device()]);
        microphone.set_muted(&t.device, true) = changes([t.device()]);
        microphone.in_use() = Reads(From::Apps);
        microphone.watch(Box::new(drop)) = Launcher;
        network.state() = Reads(From::Network);
        notifications.show(notification()) = Shows;
        notifications.watch(Box::new(drop)) = Launcher;
        notifications.remove(&t.record) = Shows;
        overlays.show(overlay()) = Shows;
        overlays.close("parade") = Shows;
        paste.paste(&t.front, 1) = changes([Exact(t.running.target())]);
        permissions.state(Permission::Clipboard, None) = Nothing;
        permissions.ask(Permission::Clipboard, None) = Launcher;
        ports.users(80) = Reads(From::Processes);
        power.stay_awake(AwakeRequest { keep_screen_on: true, longest: None }) = changes([Kind(TargetKind::Computer)]);
        power.allow_sleep() = changes([Kind(TargetKind::Computer)]);
        power.can_sleep() = Nothing;
        power.sleep() = changes([Kind(TargetKind::Computer)]);
        power.watch(Box::new(drop)) = Launcher;
        power.end_session(SessionEnd::Restart) = destroys([Kind(TargetKind::Computer)]);
        processes.info(7) = Reads(From::Processes);
        processes.load() = Reads(From::Processes);
        processes.stop(&t.process, StopHow::Ask) = destroys([Exact(t.process.target())]);
        region.details() = Nothing;
        screen_capture.all_screens() = Reads(From::Screen);
        screen_capture.pick_area() = Interrupts(From::Screen);
        screen_capture.pick_color() = Interrupts(From::Screen);
        secrets.get(&SecretName::AiKey) = Launcher;
        secrets.set(&SecretName::AiKey, Secret(Vec::new())) = Launcher;
        secrets.delete(&SecretName::AiKey) = Launcher;
        selection.text(&t.front, MayAsk::No) = Reads(From::Selection);
        selection.text(&t.front, MayAsk::Yes) = Interrupts(From::Selection);
        selection.text_by_copying(&t.front, MayAsk::No) = Copies;
        selection.text_by_copying(&t.front, MayAsk::Yes) = Interrupts(From::Selection);
        sounds.play(Vec::new()) = Shows;
        speech.voices() = Nothing;
        speech.speak(SpeechRequest { text: String::new(), voice: None }) = Shows;
        speech.set_paused(true) = Shows;
        speech.stop() = Shows;
        system_index.search(query(false), Default::default()) = Reads(From::FileNames);
        system_index.search(query(true), Default::default()) = Reads(From::Files);
        text_recognition.recognize(&t.bitmap) = Nothing;
        trash.summary() = Reads(From::FileNames);
        trash.empty() = destroys([Kind(TargetKind::Trash)]);
        trash.put(&t.file) = changes([t.file()]);
        trash.put_back(&t.file, NEW) = changes([t.file(), path(NEW)]);
        windows.front() = Reads(From::Apps);
        windows.list() = Reads(From::Apps);
        windows.focus(&t.window) = changes([Exact(t.window.target())]);
        windows.place(&t.window, RECT) = changes([Exact(t.window.target())]);
        windows.screens() = Nothing;
    }
}

const SOURCES: [ReadSource; 11] = [
    From::Selection,
    From::Clipboard,
    From::ClipboardHistory,
    From::Files,
    From::FileNames,
    From::Screen,
    From::Apps,
    From::Processes,
    From::Network,
    From::Computer,
    From::Saved,
];

/// Whoever may look inside files may also know their names.
fn covers(declared: ReadSource, wanted: ReadSource) -> bool {
    declared == wanted || (declared, wanted) == (From::Files, From::FileNames)
}

fn entry() -> ActionSpec {
    static ENTRY: LazyLock<ActionSpec> = LazyLock::new(|| {
        toml::from_str(
            r#"
number = 1
id = "victim"
title = "Victim"
does = "Stands in for any action"
enter = "Do it"
icon = "circle"
kind = "useful"
group = "system"
view = "form"
reach = "outside"
platforms = ["macos", "windows"]
[[operations]]
id = "run"
risk = "change"
opens = ["mail"]
ai = "offered"
ai_description = "Runs."
timeout_ms = 1000
state = "ready"
as_you_type = true
"#,
        )
        .unwrap()
    });
    ENTRY.clone()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Preparing,
    /// In `execute`, before `recheck`.
    Running,
    Open,
}

/// Everything that the guard goes by.
#[derive(Debug, Clone)]
pub struct Setup {
    risk: Risk,
    declared: Vec<ReadSource>,
    noted: Vec<ReadSource>,
    targets: Vec<Target>,
    stage: Stage,
    trigger: Trigger,
    caller: Caller,
}

impl Setup {
    /// Lets through whatever needs no more than these targets.
    pub fn open(targets: Vec<Target>) -> Self {
        Self {
            risk: Risk::Destroy,
            declared: SOURCES.to_vec(),
            noted: SOURCES.to_vec(),
            targets,
            stage: Stage::Open,
            trigger: Trigger::Enter,
            caller: Caller::Person,
        }
    }

    fn operation(&self) -> Operation {
        let mut entry = entry();
        entry.operations[0].risk = self.risk;
        entry.operations[0].reads.clone_from(&self.declared);
        Operation::of(&entry, &OperationId::fixed("run")).unwrap()
    }

    pub fn look<T>(&self, services: &dyn Services, look: impl FnOnce(&Context) -> T) -> T {
        let operation = self.operation();
        let context = Context::new(&operation, services)
            .started_by(self.caller.clone(), self.trigger)
            .in_front(things().front);
        if self.stage == Stage::Preparing {
            return look(&context);
        }
        let mut call = context.call(Input::default()).does("Does it");
        call.targets.clone_from(&self.targets);
        call = self
            .noted
            .iter()
            .fold(call, |call, from| call.read(*from, "Something"));
        let call = operation.check(&self.caller, self.trigger, call).unwrap();
        let call = if self.caller == Caller::Person {
            UncheckedCall::by_person(call, whole_hold(), Some(after(1))).unwrap()
        } else {
            let yes = yes(card(&call).answer(ApprovalChoice::RunAndShow, whole_hold()));
            yes.redeem(call, after(10)).unwrap().call
        };
        let running = context.to_execute(&call);
        if self.stage == Stage::Open {
            call.recheck(&self.targets).unwrap();
        }
        look(&running)
    }

    fn allows(&self, need: &Need) -> bool {
        let is_open = self.stage == Stage::Open;
        let is_preparing = self.stage == Stage::Preparing;
        let pressed = self.trigger == Trigger::Enter;
        let reads = |source| {
            let among = |list: &[ReadSource]| list.iter().any(|one| covers(*one, source));
            among(&self.declared) && (is_preparing || among(&self.noted))
        };
        match need {
            Nothing => true,
            Reads(source) => reads(*source),
            Interrupts(source) => reads(*source) && is_open && pressed,
            Copies => {
                let for_the_input = is_preparing && self.caller == Caller::Person;
                reads(From::Selection) && pressed && (is_open || for_the_input)
            }
            Shows => is_open,
            Keeps => is_open && (self.caller == Caller::Person || self.risk > Risk::Read),
            Acts(risk, things) => {
                let named = |thing: &Thing| self.targets.iter().any(|one| thing.fits(one));
                is_open && self.risk >= *risk && things.iter().all(named)
            }
            Launcher => false,
        }
    }
}

/// After the check and everything the person has to do.
fn started(operation: &Operation, call: ResolvedCall) -> UncheckedCall {
    let call = operation.check(&Caller::Person, Trigger::Enter, call);
    UncheckedCall::by_person(call.unwrap(), whole_hold(), Some(after(1))).unwrap()
}

/// Calls that name all of this, and calls that get one of them wrong.
fn calls_for(need: &Need) -> Vec<Vec<Target>> {
    let other = Target::new(TargetKind::Extension, "other", "Other").fact("seen", 1_u32);
    let Acts(_, things) = need else {
        return vec![vec![other]];
    };
    let good: Vec<_> = things.iter().map(Thing::target).collect();
    if good.is_empty() {
        return vec![vec![other]];
    }
    let mut all = vec![good.clone()];
    for at in 0..good.len() {
        let mut call = |wrong: Target| {
            let mut targets = good.clone();
            targets[at] = wrong;
            all.push(targets);
        };
        call(other.clone());
        let this = &good[at];
        call(this.clone().fact("another", 1_u32));
        // One without any fact never gets past `check`.
        if this.facts.len() > 1 {
            let mut fewer = this.clone();
            fewer.facts.pop_first();
            call(fewer);
        }
        call(Target {
            facts: this
                .facts
                .keys()
                .map(|name| (name.clone(), 9_u32.into()))
                .collect(),
            ..this.clone()
        });
        call(Target {
            id: format!("{}x", this.id),
            ..this.clone()
        });
        call(Target {
            kind: TargetKind::Extension,
            ..this.clone()
        });
    }
    all
}

/// What is declared and what is noted. A note without its source in the entry
/// never gets past `check`.
fn sources_for(need: &Need) -> Vec<(Vec<ReadSource>, Vec<ReadSource>)> {
    let source = match need {
        Reads(source) | Interrupts(source) => *source,
        Copies => From::Selection,
        _ => return vec![(vec![], vec![]), (SOURCES.to_vec(), SOURCES.to_vec())],
    };
    let others: Vec<_> = SOURCES
        .into_iter()
        .filter(|other| !covers(*other, source))
        .collect();
    vec![
        (vec![], vec![]),
        (vec![source], vec![source]),
        (SOURCES.to_vec(), SOURCES.to_vec()),
        (SOURCES.to_vec(), vec![]),
        (SOURCES.to_vec(), others.clone()),
        (others.clone(), others),
    ]
}

/// Every combination of the rest, for one need.
fn setups_for(need: &Need) -> Vec<Setup> {
    let mut all = Vec::new();
    for targets in calls_for(need) {
        for (declared, noted) in sources_for(need) {
            for risk in [Risk::Read, Risk::Change, Risk::Destroy] {
                for stage in [Stage::Preparing, Stage::Running, Stage::Open] {
                    for trigger in [Trigger::Typing, Trigger::Enter] {
                        for caller in [Caller::Person, model()] {
                            all.push(Setup {
                                risk,
                                declared: declared.clone(),
                                noted: noted.clone(),
                                targets: targets.clone(),
                                stage,
                                trigger,
                                caller,
                            });
                        }
                    }
                }
            }
        }
    }
    all
}

/// Tries it in every way and compares the answers with what it needs.
fn holds(name: &str, need: &Need, attempt: impl Fn(&Context, &Fake) -> bool) {
    let mut ever = false;
    for setup in setups_for(need) {
        // The words of a mail link leave, and nothing leaves on a key press.
        let opens_mail = setup.targets.iter().any(|one| one.kind == TargetKind::Link);
        if opens_mail && setup.trigger == Trigger::Typing {
            continue;
        }
        let services = Fake::on(System::Macos);
        let passed = setup.look(&services, |context| attempt(context, &services));
        assert_eq!(passed, setup.allows(need), "{name} with {setup:#?}");
        ever |= passed;
    }
    assert_eq!(ever, !matches!(need, Launcher), "{name}");
}

#[test]
fn every_method_needs_what_its_line_says() {
    let things = things();
    for (name, need, attempt) in methods() {
        holds(name, &need(&things), |context, _| {
            attempt(context.platform(), &things)
        });
    }
}

#[test]
fn what_is_in_front_the_settings_and_the_screen_have_a_guard_too() {
    holds("front", &Reads(From::Apps), |context, _| {
        context.front().is_ok_and(|front| front.app.is_some())
    });
    holds("setting", &Reads(From::Saved), |context, _| {
        context.setting(&NOTES_FILE).is_ok()
    });
    holds("screen", &Shows, |context, services| {
        context.services().screen().show(Screen::default());
        !services.shown.0.lock().unwrap().is_empty()
    });
}

#[test]
fn no_method_of_the_guard_is_left_out_here() {
    let source = include_str!("../../src/action/guard.rs");
    let table = source.split("\nguard! {\n").nth(1).unwrap();
    let table = table.split("\n}\n").next().unwrap();
    let line =
        Regex::new(r"^    \w+ (?<part>\w+) \{$|^        (?<method>\w+)\(.* = Need::").unwrap();
    let mut part = "";
    let mut in_the_guard = BTreeSet::new();
    for text in table.lines().filter(|text| *text != "    }") {
        let found = line.captures(text).expect(text);
        match found.name("part") {
            Some(name) => part = name.as_str(),
            None => {
                in_the_guard.insert(format!("{part}.{}", &found["method"]));
            }
        }
    }
    let here: BTreeSet<_> = methods()
        .into_iter()
        .map(|(name, ..)| name.to_owned())
        .collect();
    assert_eq!(in_the_guard, here);
}

/// The region is nobody's secret, so an action has it while the person types.
#[test]
fn an_action_gets_each_part_of_the_region_as_it_was_set() {
    let us = RegionDetails {
        locale: "en-US".to_owned(),
        currency: Some("USD".to_owned()),
        first_weekday: Weekday::Sunday,
        decimal_mark: '.',
        grouping_mark: Some(','),
        date_order: DateOrder::MonthDayYear,
        clock_24: false,
        fahrenheit: Some(true),
        measures: Measures::Us,
    };
    let elsewhere = RegionDetails {
        locale: "de-DE-u-co-phonebk".to_owned(),
        currency: None,
        first_weekday: Weekday::Monday,
        decimal_mark: ',',
        grouping_mark: None,
        date_order: DateOrder::DayMonthYear,
        clock_24: true,
        fahrenheit: None,
        measures: Measures::Metric,
    };
    for region in [us, elsewhere] {
        let mut services = Fake::on(System::Macos);
        services.region = Box::new(FakeRegion(region.clone()));
        let setup = Setup {
            declared: Vec::new(),
            noted: Vec::new(),
            stage: Stage::Preparing,
            trigger: Trigger::Typing,
            ..Setup::open(Vec::new())
        };
        let found = setup.look(&services, |context| context.platform().region().details());
        assert_eq!(found, Ok(region));
    }
}

fn saved<T>(answer: Stored<'_, T>) -> bool {
    wait_for(answer).is_ok()
}

fn change(collection: Collection, expected: Option<u64>, body: Option<Json>) -> RecordChange {
    RecordChange {
        collection,
        id: RecordId::fixed("r1"),
        expected,
        body,
    }
}

#[test]
fn every_collection_is_read_and_changed_only_as_its_kind_allows() {
    use Collection::{
        Chats, Clipboard, ExtensionData, Journal, NetworkLog, Rates, RenameUndo, SearchHistory,
        Timers, VolumeUndo, Weather, WeatherPlaces,
    };
    let id = RecordId::fixed("r1");
    for one in Collection::ALL.iter().copied() {
        let launchers = matches!(one, Journal | Chats | ExtensionData | NetworkLog);
        let read = match one {
            _ if launchers => Launcher,
            Rates => Nothing,
            Clipboard => Reads(From::ClipboardHistory),
            _ => Reads(From::Saved),
        };
        holds(&format!("{one:?}"), &read, |context, _| {
            let records = context.services().records();
            let found = saved(records.get(one, &id));
            assert_eq!(saved(records.list(one)), found);
            found
        });

        let record = Target::new(TargetKind::Record, format!("{one:?}/r1"), "");
        let kept = !matches!(one, Rates | RenameUndo | Timers | VolumeUndo | Weather);
        for (expected, body) in [
            (None, Some(Json(1.into()))),
            (Some(0), Some(Json(1.into()))),
            (Some(3), Some(Json(1.into()))),
            (None, None),
            (Some(0), None),
            (Some(3), None),
        ] {
            let named = match expected {
                _ if !kept => vec![],
                Some(0) => vec![],
                Some(version) => vec![Exact(record.clone().fact("version", version))],
                None => vec![Id(record.clone())],
            };
            let is_new = expected == Some(0);
            let need = match (one, &body) {
                _ if launchers => Launcher,
                (Rates | Weather, Some(_)) => Shows,
                (SearchHistory | WeatherPlaces, Some(_)) if is_new => Keeps,
                (Clipboard, Some(_)) if is_new => changes(named),
                (Clipboard | SearchHistory, _) => destroys(named),
                _ => changes(named),
            };
            let name = format!("{one:?} at {expected:?} becomes {body:?}");
            holds(&name, &need, |context, services| {
                let old = Record {
                    id: id.clone(),
                    version: 3,
                    changed_at: Timestamp(0),
                    stamp: None,
                    body: Json(0.into()),
                };
                if expected != Some(0) {
                    let mut records = services.records.0.lock().unwrap();
                    records.insert((one, id.clone()), old);
                }
                let changes = vec![change(one, expected, body.clone())];
                saved(context.services().records().change(changes))
            });
        }
    }
}

/// One change that is refused stops those next to it.
#[test]
fn records_change_together_or_not_at_all() {
    let services = Fake::on(System::Macos);
    let rates = change(Collection::Rates, None, Some(Json(1.into())));
    let journal = change(Collection::Journal, None, Some(Json(1.into())));
    let other = Target::new(TargetKind::Setting, "other", "Other").fact("seen", 1_u32);
    Setup::open(vec![other]).look(&services, |context| {
        let records = context.services().records();
        assert!(!saved(records.change(vec![rates.clone(), journal.clone()])));
        assert!(!saved(records.change(vec![journal, rates.clone()])));
        assert!(services.records.0.lock().unwrap().is_empty());
        assert!(saved(records.change(vec![rates])));
    });
}

/// A yes to one operation gives nothing to another, also if only the action
/// differs.
#[test]
fn a_call_opens_the_guard_only_for_its_own_operation() {
    let trash = Target::new(TargetKind::Trash, "trash", "The Trash").fact("items", 1_u32);
    let setup = Setup::open(vec![trash.clone()]);
    let own = setup.operation();
    let mut elsewhere = entry();
    elsewhere.id = ActionId::fixed("bystander");
    elsewhere.operations[0].risk = Risk::Destroy;
    let bystander = Operation::of(&elsewhere, &OperationId::fixed("run")).unwrap();
    let services = Fake::on(System::Macos);
    let empties = |operation: &Operation| {
        let call = Context::new(&own, &services)
            .call(Input::default())
            .does("Empties the Trash")
            .target(trash.clone());
        let call = started(&own, call);
        let context = Context::new(operation, &services).to_execute(&call);
        call.recheck(std::slice::from_ref(&trash)).unwrap();
        context.platform().trash().empty().passed()
    };
    assert!(empties(&own));
    assert!(!empties(&bystander));
}

/// Whoever asked decides what is allowed, and the call knows who that was. The
/// context can be one that was made before.
#[test]
fn a_running_call_says_who_started_it_and_how() {
    let mut entry = entry();
    entry.operations[0].risk = Risk::Read;
    entry.operations[0].as_you_type = true;
    let operation = Operation::of(&entry, &OperationId::fixed("run")).unwrap();
    let keeps = |caller: Caller, trigger, before: (Caller, Trigger)| {
        let services = Fake::on(System::Macos);
        let preparing = Context::new(&operation, &services).started_by(before.0, before.1);
        let call = preparing.call(Input::default()).does("Looks at it");
        let call = operation.check(&caller, trigger, call).unwrap();
        let call = match caller {
            Caller::Person => UncheckedCall::by_person(call, whole_hold(), None).unwrap(),
            _ => UncheckedCall::by_relaxed_read(call, &operation, None).unwrap(),
        };
        let context = preparing.to_execute(&call);
        assert_eq!((context.caller(), context.trigger()), (&caller, trigger));
        call.recheck(&[]).unwrap();
        let new = change(Collection::SearchHistory, Some(0), Some(Json(1.into())));
        saved(context.services().records().change(vec![new]))
    };
    let (person, typing, enter) = (Caller::Person, Trigger::Typing, Trigger::Enter);
    assert!(keeps(person.clone(), enter, (model(), typing)));
    assert!(keeps(person.clone(), typing, (model(), enter)));
    assert!(!keeps(model(), enter, (person, typing)));
}

/// The action that adds to the notes tells the person instead of writing to
/// another file.
#[test]
fn an_operation_hears_what_is_wrong_with_a_setting() {
    let mut services = Fake::on(System::Macos);
    let read = |services: &Fake| {
        let setup = Setup::open(Vec::new());
        let setup = Setup {
            stage: Stage::Preparing,
            ..setup
        };
        let reading = setup.look(services, |context| context.setting(&NOTES_FILE).unwrap());
        (reading.value, reading.problem.is_some())
    };
    assert_eq!(read(&services), (String::new(), false));
    services.settings.0 = Document::parse("notes.file = 5").unwrap();
    assert_eq!(read(&services), (String::new(), true));
}

/// Tries it while a call runs that names only these.
fn with_named<T>(targets: Vec<Target>, attempt: impl FnOnce(&dyn Platform) -> T) -> T {
    Setup::open(targets).look(&Fake::on(System::Macos), |context| {
        attempt(context.platform())
    })
}

pub fn seen((kind, id): (TargetKind, &str)) -> Target {
    Target::new(kind, id, id).fact("seen", 1_u32)
}

/// What the guard says no with.
fn no<T>(answer: Later<'_, T>) -> String {
    match wait_for(answer).map(drop) {
        Err(CapabilityError::Blocked(why)) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_path_opens_only_if_the_call_names_it_and_it_is_here() {
    let opens = |named: (TargetKind, &str), path: &str| {
        let what = OpenTarget::Path(path.to_owned());
        let [says_so, only_names] = [seen(named).opened(), seen(named)].map(|target| {
            with_named(vec![target], |platform| {
                let opened = platform.apps().open(&what, None).passed();
                (platform.file_manager().reveal(path).passed(), opened)
            })
        });
        assert_eq!(says_so.0, says_so.1);
        assert_eq!(only_names, (says_so.0, false), "{path}");
        says_so.1
    };
    assert!(opens((TargetKind::File, PATH), PATH));
    assert!(opens((TargetKind::Folder, "/tmp"), "/tmp"));
    assert!(!opens((TargetKind::File, "/tmp/other.app"), PATH));
    assert!(!opens((TargetKind::Folder, "/tmp"), PATH));
    assert!(!opens((TargetKind::Record, PATH), PATH));
    for network in NETWORK {
        assert!(!opens((TargetKind::File, network), network), "{network}");
    }
}

const NETWORK: [&str; 3] = [
    r"\\evil.example\share\x",
    "//evil.example/x",
    "/net/evil.example/x",
];

/// Asking the system about a path on a server is enough to connect to it.
#[test]
fn no_method_takes_a_path_that_is_not_on_this_computer() {
    type Attempt = fn(&dyn Platform, &FileInfo, &OpenTarget) -> Answer<()>;
    macro_rules! attempts {
        (|$file:ident, $what:ident| $($part:ident.$method:ident($($given:expr),*);)*) => {
            [$((
                concat!(stringify!($part), ".", stringify!($method)),
                (|platform, $file, $what| {
                    let _: (&FileInfo, &OpenTarget) = ($file, $what);
                    wait_for(platform.$part().$method($($given),*)).map(drop)
                }) as Attempt,
            )),*]
        };
    }
    let below = |folders: &[&str], contents| IndexQuery {
        folders: folders.iter().map(|&folder| folder.to_owned()).collect(),
        ..query(contents)
    };
    // The first one is always here.
    fn copied(path: &str) -> ClipboardContents {
        ClipboardContents {
            files: vec![PATH.to_owned(), path.to_owned()],
            ..ClipboardContents::default()
        }
    }
    let attempts = attempts! { |file, what|
        apps.open(what, None);
        apps.usual_for(what);
        apps.that_open(what);
        file_manager.reveal(&file.path);
        files.info(&file.path);
        files.list(&file.path);
        files.read(file, 0, 1);
        files.create(&file.path, b"");
        files.append(file, b"");
        files.cut_end(file, b"");
        files.rename(file, "b.txt");
        trash.put(file);
        trash.put_back(file, NEW);
        trash.put_back(&FileInfo { path: "/tmp/other.txt".to_owned(), ..file.clone() }, &file.path);
        clipboard.write(copied(&file.path), CopyPrivacy::ThisComputer);
    };
    for path in NETWORK.into_iter().chain(["a.txt", "", PATH]) {
        let is_here = path == PATH;
        let at = |path: &str| FileInfo {
            path: path.to_owned(),
            ..things().file
        };
        let (file, what) = (at(path), OpenTarget::Path(path.to_owned()));
        let holds = |name: &str, stage, answer: Answer<()>| match answer.unwrap_err() {
            CapabilityError::Unsupported(_) => assert!(is_here, "{name} {path}"),
            CapabilityError::Blocked(why) => {
                assert_eq!(
                    why.contains("not on this computer"),
                    !is_here,
                    "{name}: {why}"
                );
                assert!(!is_here || stage == Stage::Preparing, "{name}: {why}");
            }
            other => panic!("{name}: {other:?}"),
        };
        for stage in [Stage::Preparing, Stage::Open] {
            let setup = Setup {
                stage,
                ..Setup::open(vec![
                    file.target().opened().renamed("b.txt"),
                    at("/tmp/other.txt").target(),
                    file_at(NEW).fact("seen", 1_u32),
                    seen((TargetKind::Clipboard, "clipboard")),
                ])
            };
            setup.look(&Fake::on(System::Macos), |context| {
                let platform = context.platform();
                for (name, attempt) in attempts {
                    holds(name, stage, attempt(platform, &file, &what));
                }
                for (folders, contents) in [(vec!["/tmp", path], false), (vec![path], true)] {
                    let query = below(&folders, contents);
                    let found = platform.system_index().search(query, Default::default());
                    holds("system_index.search", stage, wait_for(found).map(drop));
                }
            });
        }
    }
    let all = methods().into_iter().map(|(name, ..)| name);
    for name in all.filter(|name| name.starts_with("files.") || name.starts_with("trash.put")) {
        assert!(attempts.iter().any(|(tried, _)| *tried == name), "{name}");
    }
}

/// Which app opens a link is asked before anyone sees the link.
#[test]
fn nobody_is_asked_about_a_link_that_nobody_may_open() {
    let asks = |link: &str| {
        let what = OpenTarget::Link(link.to_owned());
        [Stage::Preparing, Stage::Open].map(|stage| {
            let setup = Setup {
                stage,
                ..Setup::open(vec![seen((TargetKind::App, "com.example.notes"))])
            };
            setup.look(&Fake::on(System::Windows), |context| {
                let apps = context.platform().apps();
                let answers = [
                    wait_for(apps.usual_for(&what)).map(drop),
                    wait_for(apps.that_open(&what)).map(drop),
                ];
                answers.map(|answer| match answer.unwrap_err() {
                    CapabilityError::Unsupported(_) => true,
                    CapabilityError::Blocked(why) => {
                        assert!(why.contains("a link that nobody may open"), "{why}");
                        false
                    }
                    other => panic!("{other:?}"),
                })
            })
        })
    };
    for link in ["https://example.com/", LINK, "notes://today"] {
        assert_eq!(asks(link), [[true; 2]; 2], "{link}");
    }
    for link in [
        "file://evil.example/x.txt",
        "//evil.example/x",
        r"\\evil.example\x",
        "search-ms:x",
        PATH,
        "",
    ] {
        assert_eq!(asks(link), [[false; 2]; 2], "{link}");
    }
}

/// Nobody saw what a link file leads to, and the card only has its name. So a
/// person sees how far it reaches, and a model gets no card.
#[test]
fn a_file_that_only_stands_for_something_else_is_opened_by_a_person_only() {
    let link = |place: Option<&str>| FileInfo {
        leads_to: place.map(str::to_owned),
        kind: FileKind::Link,
        ..things().file
    };
    let at = |path: &str| FileInfo {
        path: path.to_owned(),
        ..things().file
    };
    for (file, stands_for_another) in [
        (at("/tmp/invoice.webloc"), true),
        (at("/tmp/a.URL"), true),
        (at("/tmp/a.url."), true),
        (at("/tmp/a.fileloc"), true),
        (at(r"C:\a\a.lnk"), true),
        (link(Some("/tmp/a.webloc")), true),
        (link(Some("b.txt")), true),
        // Nobody could read where it leads.
        (link(None), true),
        (at("/tmp/a.pdf"), false),
    ] {
        let mut setup = Setup::open(vec![file.target().opened()]);
        setup.risk = Risk::Change;
        let operation = setup.operation();
        let services = Fake::on(System::Macos);
        let context = Context::new(&operation, &services);
        let opens = |target| {
            context
                .call(Input::default())
                .does("Opens it")
                .target(target)
        };
        let reach = match stands_for_another {
            true => Reach::Unseen,
            false => Reach::Computer,
        };
        assert_eq!(opens(file.target().opened()).reach(), reach, "{file:?}");
        // What it only shows, renames or moves reaches no farther.
        let named = opens(file.target().renamed("b"));
        assert_eq!(named.reach(), Reach::Computer, "{file:?}");
        operation.check(&model(), Trigger::Enter, named).unwrap();

        let by = |caller| {
            let call = opens(file.target().opened());
            operation.check(&caller, Trigger::Enter, call).map(drop)
        };
        assert_eq!(by(Caller::Person), Ok(()), "{file:?}");
        // The second file counts as much as the first one.
        let second = opens(at("/tmp/first.pdf").target().opened());
        let second = second.target(file.target().opened());
        assert_eq!(second.reach(), reach, "{file:?}");
        let second = operation.check(&model(), Trigger::Enter, second);
        for by_a_model in [by(model()), second.map(drop)] {
            match by_a_model {
                Ok(()) => assert!(!stands_for_another, "{file:?}"),
                Err(why) => {
                    assert!(stands_for_another, "{file:?}");
                    assert!(why.contains("only stands for something else"), "{why}");
                }
            }
        }
        let what = OpenTarget::Path(file.path.clone());
        let opened = |setup: &Setup| {
            setup.look(&services, |context| {
                wait_for(context.platform().apps().open(&what, None))
            })
        };
        assert!(opened(&setup).passed(), "{file:?}");
        // Without a word about it in the call, not even a person opens it.
        setup.targets = vec![file.target()];
        let why = opened(&setup).unwrap_err().to_string();
        assert!(why.contains("does not say that it opens"), "{why}");
    }
}

/// `create` gets the folder on the card or the whole path. A file from the trash
/// had a name before, so there the card shows it.
#[test]
fn a_new_file_goes_only_where_the_call_says() {
    let file = things().file;
    let goes = |named: (TargetKind, &str), path: &str| {
        let created = with_named(vec![seen(named)], |platform| {
            platform.files().create(path, b"").passed()
        });
        let put_back = with_named(vec![seen(named), file.target()], |platform| {
            platform.trash().put_back(&file, path).passed()
        });
        assert_eq!(put_back, created && named.0 == TargetKind::File, "{path}");
        created
    };
    for (folder, path) in [
        ("/tmp", "/tmp/new.txt"),
        ("/tmp/", "/tmp/new.txt"),
        ("/", "/new.txt"),
        (r"C:\Users\me", r"C:\Users\me\new.txt"),
        (r"E:\", r"E:\new.txt"),
    ] {
        assert!(goes((TargetKind::Folder, folder), path), "{path}");
        assert!(goes((TargetKind::File, path), path), "{path}");
        assert!(!goes((TargetKind::File, folder), path), "{path}");
        assert!(!goes((TargetKind::Folder, "/tmp/other"), path), "{path}");
    }
    for path in ["/tmp/deeper/new.txt", "/tmp/../new.txt", "/tmp.txt"] {
        assert!(!goes((TargetKind::Folder, "/tmp"), path), "{path}");
    }
    for network in NETWORK {
        assert!(!goes((TargetKind::File, network), network), "{network}");
    }
    assert!(!goes((TargetKind::Folder, "/net/evil.example"), NETWORK[2]));
}

#[test]
fn a_file_is_renamed_only_within_its_folder() {
    let renames = |path: &str, name: &str| {
        let mut file = things().file;
        path.clone_into(&mut file.path);
        with_named(vec![file.target().renamed(name)], |platform| {
            platform.files().rename(&file, name).passed()
        })
    };
    assert!(renames("/tmp/a.txt", "b: c.txt"));
    assert!(renames(r"C:\a.txt", "b.txt"));
    for name in ["", ".", "..", "../b", "/b", "c/b", r"c\b", "b\0"] {
        assert!(!renames("/tmp/a.txt", name), "{name:?}");
    }
    assert!(!renames(r"C:\a.txt", "b.txt:hidden"));
    assert!(!renames(r"C:\a.txt:hidden", "b.txt"));
}

/// The card shows the name that the file gets, so it gets no other, also not the
/// one that is meant for the file next to it.
#[test]
fn a_file_gets_only_the_name_that_the_call_says() {
    let at = |path: &str| FileInfo {
        path: path.to_owned(),
        ..things().file
    };
    let (a, b) = (at("/tmp/a.txt"), at("/tmp/b.txt"));
    let targets = vec![
        a.target().renamed("bill.txt"),
        b.target().renamed("a.txt"),
        at("/tmp/c.txt").target(),
        file_at("/tmp/free.txt"),
        Target::new(TargetKind::Folder, "/tmp", "tmp"),
    ];
    let setup = Setup {
        risk: Risk::Change,
        ..Setup::open(targets)
    };
    setup.look(&Fake::on(System::Macos), |context| {
        let files = context.platform().files();
        for (file, name, may) in [
            (&a, "bill.txt", true),
            (&b, "a.txt", true),
            (&a, "sneck-rename-1.txt", true),
            (&a, "bill.command", false),
            (&a, "Bill.txt", false),
            (&a, "a.txt", false),
            (&a, "b.txt", false),
            (&a, "free.txt", false),
            (&a, "sneck-rename-1.command", false),
            (&b, "bill.txt", false),
            // The call names this one and says nothing about a new name.
            (&at("/tmp/c.txt"), "bill.txt", false),
            (&at("/tmp/c.txt"), "free.txt", false),
            (&at("/tmp/c.txt"), "sneck-rename-1.txt", false),
            (&at("/tmp/d.txt"), "bill.txt", false),
        ] {
            let what = format!("{} to {name}", file.path);
            assert_eq!(files.rename(file, name).passed(), may, "{what}");
        }
        let why = no(files.rename(&a, "bill.command"));
        assert!(why.contains("a name that its call does not say"), "{why}");
    });

    // The person sees it, and the hash holds it. It is no fact to look at again.
    let target = a.target().renamed("bill.txt");
    assert_eq!(target.shown, ["New name: bill.txt"]);
    assert_eq!(compare(std::slice::from_ref(&target), &[a.target()]), []);
    assert_ne!(
        CallHash::of(&naming(a.target())),
        CallHash::of(&naming(target))
    );
    let opened = a.target().opened();
    assert_eq!(compare(&[a.target()], std::slice::from_ref(&opened)), []);
    assert_ne!(
        CallHash::of(&naming(a.target())),
        CallHash::of(&naming(opened))
    );
    // Only for a file. Anything else may have facts of these names.
    let record = |name: &str| {
        let record = Target::new(TargetKind::Record, "todos/1", "Milk");
        record.fact("new_name", name).fact("opens", name == "a")
    };
    assert_eq!(compare(&[record("a")], &[record("b")]).len(), 2);
}

fn naming(target: Target) -> ResolvedCall {
    let operation = Setup::open(Vec::new()).operation();
    let services = Fake::on(System::Macos);
    let call = Context::new(&operation, &services).call(Input::default());
    let call = call.does("Changes a file");
    call.target(target)
}

/// What the call does with a file is no fact about it, so there would still be
/// nothing to look at again before it destroys something.
#[test]
fn what_a_call_does_with_a_file_is_no_fact_about_it() {
    let operation = Setup::open(Vec::new()).operation();
    let bare = file_at("/tmp/a.txt").opened().renamed("b.txt");
    let check = |target| operation.check(&Caller::Person, Trigger::Enter, naming(target));
    let refused = check(bare.clone()).unwrap_err();
    assert!(refused.contains("without a fact"), "{refused}");
    assert!(check(bare.fact("bytes", 1_u32)).is_ok());
}

/// Answers with this file, whatever is done.
struct Moves(FileInfo);

fn answer<'a, T: Send + 'a>(value: T) -> Later<'a, T> {
    Box::pin(std::future::ready(Ok(value)))
}

impl Files for Moves {
    fn create<'a>(&'a self, _path: &'a str, _contents: &'a [u8]) -> Later<'a, FileInfo> {
        answer(self.0.clone())
    }

    fn append<'a>(&'a self, _file: &'a FileInfo, _contents: &'a [u8]) -> Later<'a, FileInfo> {
        answer(self.0.clone())
    }

    fn cut_end<'a>(&'a self, _file: &'a FileInfo, _ending: &'a [u8]) -> Later<'a, FileInfo> {
        answer(self.0.clone())
    }

    fn rename<'a>(&'a self, _file: &'a FileInfo, _name: &'a str) -> Later<'a, FileInfo> {
        answer(self.0.clone())
    }
}

impl Trash for Moves {
    fn put<'a>(&'a self, _file: &'a FileInfo) -> Later<'a, Option<FileInfo>> {
        answer(Some(self.0.clone()))
    }

    fn put_back<'a>(&'a self, _file: &'a FileInfo, _to: &'a str) -> Later<'a, FileInfo> {
        answer(self.0.clone())
    }
}

/// Without an app in front nobody can say where the text would go.
#[test]
fn nothing_is_pasted_into_an_unknown_app() {
    let front = Front::default();
    let app = things().running.target();
    let pasted = Setup::open(vec![app]).look(&Fake::on(System::Macos), |context| {
        context.platform().paste().paste(&front, 1).passed()
    });
    assert!(!pasted);
}

/// While a call runs, it goes on with what it made or changed: a file that got a
/// name for a moment gets its last one, and a new one gets the name that the call
/// has for it.
#[test]
fn a_running_call_goes_on_with_what_it_made() {
    const MOMENT: &str = "sneck-rename-1.txt";
    let old = things().file;
    let made = FileInfo {
        path: format!("/tmp/{MOMENT}"),
        ..old.clone()
    };
    let mut services = Fake::on(System::Macos);
    services.files = Box::new(Moves(made.clone()));
    services.trash = Box::new(Moves(made.clone()));
    type Step = fn(&dyn Platform, &FileInfo) -> bool;
    let steps: [(Step, bool); 6] = [
        (
            |platform, _| wait_for(platform.files().create("/tmp/x", b"")).is_ok(),
            true,
        ),
        (
            |platform, old| wait_for(platform.files().append(old, b"")).is_ok(),
            false,
        ),
        (
            |platform, old| wait_for(platform.files().cut_end(old, b"")).is_ok(),
            false,
        ),
        (
            |platform, old| wait_for(platform.files().rename(old, MOMENT)).is_ok(),
            false,
        ),
        (
            |platform, old| wait_for(platform.trash().put(old)).is_ok(),
            false,
        ),
        (
            |platform, old| wait_for(platform.trash().put_back(old, NEW)).is_ok(),
            false,
        ),
    ];
    let folder = Target::new(TargetKind::Folder, "/tmp", "tmp");
    let targets = vec![
        old.target().renamed("b.txt"),
        path(NEW).target(),
        folder.fact("seen", 1_u32),
    ];
    for (number, (step, is_new)) in steps.into_iter().enumerate() {
        Setup::open(targets.clone()).look(&services, |context| {
            let platform = context.platform();
            let files = platform.files();
            let gets = |name| wait_for(files.rename(&made, name)).is_ok();
            assert!(!gets("b.txt") && !gets("new.txt"), "{number}");
            assert!(wait_for(files.append(&made, b"")).is_err(), "{number}");
            assert!(step(platform, &old), "{number}");
            assert_eq!(
                (gets("b.txt"), gets("new.txt")),
                (!is_new, is_new),
                "{number}"
            );
            assert!(!gets("c.txt"), "{number}");
            assert!(wait_for(files.append(&made, b"")).is_ok(), "{number}");
            // Something else is there by now.
            let other = FileInfo {
                bytes: made.bytes + 1,
                ..made.clone()
            };
            assert!(wait_for(files.append(&other, b"")).is_err(), "{number}");
            assert!(wait_for(platform.trash().put(&made)).is_ok(), "{number}");
        });
    }
}

/// The person saw where the file goes and not what it is called there, so a yes
/// to make or to rename one is none to open it.
#[test]
fn what_a_call_made_opens_only_if_the_call_names_it() {
    const MADE: &str = "/tmp/run.command";
    let file = things().file;
    let made = FileInfo {
        path: MADE.to_owned(),
        ..file.clone()
    };
    type Step = fn(&dyn Platform, &FileInfo) -> bool;
    let steps: [Step; 3] = [
        |platform, _| wait_for(platform.files().create(MADE, b"")).is_ok(),
        |platform, file| wait_for(platform.files().rename(file, "run.command")).is_ok(),
        |platform, file| wait_for(platform.trash().put_back(file, MADE)).is_ok(),
    ];
    let folder = Target::new(TargetKind::Folder, "/tmp", "tmp");
    let vague = vec![file.target().renamed("run.command"), folder];
    let with = |made: Target| {
        let mut targets = vague.clone();
        targets.push(made);
        targets
    };
    for (number, step) in steps.into_iter().enumerate() {
        let mut services = Fake::on(System::Macos);
        services.files = Box::new(Moves(made.clone()));
        services.trash = Box::new(Moves(made.clone()));
        for (targets, shows, opens) in [
            (vague.clone(), false, false),
            (with(file_at(MADE)), true, false),
            (with(file_at(MADE).opened()), true, true),
        ] {
            let setup = Setup {
                risk: Risk::Change,
                ..Setup::open(targets)
            };
            setup.look(&services, |context| {
                let platform = context.platform();
                // Only `put_back` needs the whole path for itself.
                assert_eq!(step(platform, &file), number < 2 || shows);
                let what = OpenTarget::Path(MADE.to_owned());
                assert_eq!(platform.apps().open(&what, None).passed(), opens);
                assert_eq!(platform.file_manager().reveal(MADE).passed(), shows);
            });
        }
    }
}

/// One line for each condition of a relaxed read. Without any of them a model
/// would do something that nobody saw.
#[test]
fn a_relaxed_read_only_reads() {
    let entry = |change: fn(&mut ActionSpec)| {
        let mut entry = entry();
        entry.operations[0].risk = Risk::Read;
        entry.operations[0].ai = AiUse::Offered;
        entry.operations[0].opens.clear();
        change(&mut entry);
        entry
    };
    let of = |entry: &ActionSpec| Operation::of(entry, &entry.operations[0].id).unwrap();
    let plain = of(&entry(|_| ()));
    let services = Fake::on(System::Macos);
    let call = |operation: &Operation| {
        let call = Context::new(operation, &services).call(Input::default());
        call.does("Looks at it")
    };
    let cloud = Destination::fixed("api.example.com");
    let at_home = Destination::fixed("192.168.1.20:11434");
    // `own` is the operation that the call was checked for.
    let relaxed = |caller: Caller, call, own: &Operation, operation: &Operation, goes_to| {
        let call = own.check(&caller, Trigger::Enter, call).unwrap();
        match UncheckedCall::by_relaxed_read(call, operation, goes_to) {
            Ok(_) => true,
            Err(why) => {
                assert_eq!(why, ApprovalError::Missing);
                false
            }
        }
    };
    let allowed = |call, own, goes_to| relaxed(model(), call, own, own, goes_to);
    assert!(allowed(call(&plain), &plain, None));
    assert!(allowed(call(&plain), &plain, Some(&cloud)));
    let by_person = relaxed(Caller::Person, call(&plain), &plain, &plain, None);
    assert!(!by_person, "a person starts it with a press");

    // The entry has to be the one of this call.
    for other in [
        of(&entry(|entry| entry.id = ActionId::fixed("bystander"))),
        of(&entry(|entry| {
            entry.operations[0].id = OperationId::fixed("walk");
        })),
    ] {
        let swapped = relaxed(model(), call(&other), &other, &plain, None);
        assert!(!swapped, "{:?}", other.name());
    }
    // Nobody can see what an extension does, also with an entry of its own.
    let tool = Operation::tool(
        ExtensionId::fixed("http.cat"),
        plain.name().action.clone(),
        plain.spec().clone(),
    );
    let mut asks = call(&tool);
    asks.tool_input = Some(Json(serde_json::json!({})));
    let itself = Target::new(TargetKind::Extension, "http.cat", "HTTP Cat");
    let asks = asks.target(itself.fact("commit", "4ed4860"));
    assert!(!allowed(asks, &tool, None));

    // The entry offers it, as something that reads.
    let changes = of(&entry(|entry| entry.operations[0].risk = Risk::Change));
    let named = call(&changes).target(things().file.target());
    assert!(!allowed(named, &changes, None));
    let asks_always = of(&entry(|entry| entry.operations[0].ai = AiUse::AlwaysAsks));
    assert!(!allowed(call(&asks_always), &asks_always, None));

    // The call asks nothing, sends nothing and opens nothing.
    let sends = of(&entry(|entry| {
        entry.operations[0].sends_to = vec![to_example()];
        entry.operations[0].opens = vec![LinkKind::Mail];
    }));
    assert!(allowed(call(&sends), &sends, None));
    let link = Target::new(TargetKind::Link, LINK, LINK);
    for other in [
        call(&sends).confirm("Really?"),
        call(&sends).send(HostName::fixed("example.com"), Vec::new()),
        call(&sends).target(link),
    ] {
        assert!(!allowed(other.clone(), &sends, None), "{other:?}");
    }

    // Something private stays with a model on this computer.
    let private = of(&entry(|entry| {
        entry.operations[0].reads = vec![From::Saved]
    }));
    for call in [call(&private), call(&private).read(From::Saved, "3 to-dos")] {
        assert!(allowed(call.clone(), &private, None));
        for elsewhere in [&cloud, &at_home] {
            assert!(!allowed(call.clone(), &private, Some(elsewhere)));
        }
    }
}

fn to_example() -> SendsTo {
    SendsTo {
        host: SendsHost::Named(HostName::fixed("example.com")),
        inputs: Vec::new(),
    }
}

/// Words leave only to the places that the call names, and never while the
/// person types.
#[test]
fn only_what_the_call_says_is_sent() {
    let services = Fake::on(System::Macos);
    let mut entry = entry();
    entry.operations[0].risk = Risk::Read;
    entry.operations[0].as_you_type = true;
    entry.operations[0].sends_to = vec![to_example()];
    let operation = Operation::of(&entry, &OperationId::fixed("run")).unwrap();
    let preparing = Context::new(&operation, &services);
    let quiet = || preparing.call(Input::default());
    let sending = || quiet().send(HostName::fixed("example.com"), Vec::new());
    let sends_path = |context: &Context, host, path: &str| {
        let answer = wait_for(context.services().outbound().send(OutboundRequest {
            host,
            path: path.to_owned(),
            body: None,
            headers: Vec::new(),
            largest_answer: 0,
        }));
        match answer.unwrap_err() {
            Problem::Unsupported { .. } => true,
            Problem::Blocked { .. } => false,
            other => panic!("{other:?}"),
        }
    };
    let sends = |context: &Context, host| sends_path(context, host, "/");
    assert!(!sends(&preparing, HostName::fixed("example.com")));
    for (call, host, sent) in [
        (sending(), "example.com", true),
        (sending(), "evil.example", false),
        (quiet(), "example.com", false),
    ] {
        let call = started(&operation, call);
        let running = preparing.to_execute(&call);
        assert!(!sends(&running, HostName::fixed(host)), "before recheck");
        call.recheck(&[]).unwrap();
        assert_eq!(sends(&running, HostName::fixed(host)), sent, "{host}");
        let elsewhere = sends_path(&running, HostName::fixed(host), "@evil.example/");
        assert!(!elsewhere, "the path turns {host} into a name");
    }
    let check = |call| operation.check(&Caller::Person, Trigger::Typing, call);
    assert!(check(quiet()).is_ok());
    assert!(check(sending()).is_err());
}
