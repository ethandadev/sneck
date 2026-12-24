//! What each method of the guard needs, written down a second time, so that a
//! wrong word in one line of `action/guard.rs` does not go unnoticed.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use sneck_contracts::action::{
    ActionSpec, AiUse, Caller, Context, Input, LinkKind, Operation, ReadSource, ResolvedCall, Risk,
    Screen, SendsHost, SendsTo, Target, TargetKind, Trigger, UncheckedCall,
};
use sneck_contracts::approval::{ApprovalChoice, ApprovalError};
use sneck_contracts::capability::{
    Answer, AppInfo, AwakeRequest, Bitmap, CapabilityError, ClipboardContents, CopyPrivacy, Drive,
    FileInfo, FileKind, Files, Front, FullScreen, HotkeyId, IndexQuery, KeyCombo, Later, MayAsk,
    Notification, OpenTarget, OverFullScreen, OverlayMotion, OverlayRequest, Platform, ProcessInfo,
    Rect, RunningApp, Secret, SecretName, SessionEnd, SpeechRequest, StopHow, Themes, Trash,
    WindowInfo,
};
use sneck_contracts::names::{
    ActionId, AppId, Destination, DeviceName, ExtensionId, HostName, OperationId, RecordId,
};
use sneck_contracts::outbound::OutboundRequest;
use sneck_contracts::problem::Problem;
use sneck_contracts::settings::NOTES_FILE;
use sneck_contracts::storage::{Collection, Record, RecordChange, Stored};
use sneck_contracts::system::{Permission, System};
use sneck_contracts::value::{Json, Timestamp};

use crate::harness::{Fake, after, card, model, wait_for, whole_hold, yes};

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
    /// Anything of this kind will do.
    Kind(TargetKind),
}

impl Thing {
    fn fits(&self, found: &Target) -> bool {
        match self {
            Self::Exact(target) => found == target,
            Self::Id(target) => (found.kind, &found.id) == (target.kind, &target.id),
            Self::Kind(kind) => found.kind == *kind,
        }
    }

    /// The target of a call that names it. A destroying call needs a fact.
    fn target(&self) -> Target {
        let target = match self {
            Self::Exact(target) | Self::Id(target) => target.clone(),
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
use Thing::{Exact, Id, Kind};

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
struct Things {
    app: AppInfo,
    running: RunningApp,
    process: ProcessInfo,
    device: DeviceName,
    drive: Drive,
    file: FileInfo,
    front: Front,
    window: WindowInfo,
    bitmap: Bitmap,
    keys: KeyCombo,
    record: RecordId,
    link: OpenTarget,
    path: OpenTarget,
    themes: Themes,
}

const LINK: &str = "mailto:ann@example.com";
const PATH: &str = "/tmp/a.txt";
const NEW: &str = "/tmp/new.txt";
const RECT: Rect = Rect {
    x: 0,
    y: 0,
    width: 1,
    height: 1,
};

fn things() -> Things {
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

fn path(path: &str) -> Thing {
    Id(Target::new(TargetKind::File, path, path))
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
        apps.open(&t.path, None) = changes([path(PATH)]);
        apps.open(&t.path, Some(&t.app.id)) = changes([path(PATH), Id(t.app.target())]);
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
        files.rename(&t.file, "b.txt") = changes([t.file()]);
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
struct Setup {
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
    fn open(targets: Vec<Target>) -> Self {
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

    fn look<T>(&self, services: &Fake, look: impl FnOnce(&Context) -> T) -> T {
        let operation = self.operation();
        let context = Context::new(&operation, services)
            .started_by(self.caller.clone(), self.trigger)
            .in_front(things().front);
        if self.stage == Stage::Preparing {
            return look(&context);
        }
        let mut call = context.call(Input::default());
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
            .target(trash.clone());
        let call = started(&own, call);
        let context = Context::new(operation, &services).to_execute(&call);
        call.recheck(std::slice::from_ref(&trash)).unwrap();
        context.platform().trash().empty().passed()
    };
    assert!(empties(&own));
    assert!(!empties(&bystander));
}

/// Tries it while a call runs that names only these.
fn with_named(targets: &[(TargetKind, &str)], attempt: impl FnOnce(&dyn Platform) -> bool) -> bool {
    let target = |(kind, id): &(TargetKind, &str)| Target::new(*kind, *id, *id).fact("seen", 1_u32);
    let setup = Setup::open(targets.iter().map(target).collect());
    setup.look(&Fake::on(System::Macos), |context| {
        attempt(context.platform())
    })
}

#[test]
fn a_path_opens_only_if_the_call_names_it_and_it_is_here() {
    let opens = |named: (TargetKind, &str), path: &str| {
        with_named(&[named], |platform| {
            let what = OpenTarget::Path(path.to_owned());
            let opened = platform.apps().open(&what, None).passed();
            assert_eq!(platform.file_manager().reveal(path).passed(), opened);
            opened
        })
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

/// Nobody saw what a link file leads to, and the card only has its name.
#[test]
fn a_model_opens_no_file_that_only_stands_for_something_else() {
    const FILE: &str = "/tmp/invoice.webloc";
    let target = Target::new(TargetKind::File, FILE, "invoice.webloc").fact("bytes", 9_u32);
    let opens = |caller| {
        let setup = Setup {
            caller,
            ..Setup::open(vec![target.clone()])
        };
        setup.look(&Fake::on(System::Macos), |context| {
            let platform = context.platform();
            assert!(platform.file_manager().reveal(FILE).passed());
            let what = OpenTarget::Path(FILE.to_owned());
            platform.apps().open(&what, None).passed()
        })
    };
    assert!(opens(Caller::Person));
    assert!(!opens(model()));
}

#[test]
fn a_new_file_goes_only_where_the_call_says() {
    let file = things().file;
    let goes = |named: (TargetKind, &str), path: &str| {
        let created = with_named(&[named], |platform| {
            platform.files().create(path, b"").passed()
        });
        let (kind, id) = named;
        let targets = vec![Target::new(kind, id, id).fact("seen", 1_u32), file.target()];
        let put_back = Setup::open(targets).look(&Fake::on(System::Macos), |context| {
            context.platform().trash().put_back(&file, path).passed()
        });
        assert_eq!(put_back, created, "{path}");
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
        Setup::open(vec![file.target()]).look(&Fake::on(System::Macos), |context| {
            context.platform().files().rename(&file, name).passed()
        })
    };
    assert!(renames("/tmp/a.txt", "b: c.txt"));
    assert!(renames(r"C:\a.txt", "b.txt"));
    for name in ["", ".", "..", "../b", "/b", "c/b", r"c\b", "b\0"] {
        assert!(!renames("/tmp/a.txt", name), "{name:?}");
    }
    assert!(!renames(r"C:\a.txt", "b.txt:hidden"));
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

/// A file that was renamed for a moment has to get its last name too, and
/// nobody saw the name in between.
#[test]
fn a_running_call_goes_on_with_what_it_made() {
    let file = things().file;
    let made = FileInfo {
        path: "/tmp/for a moment".to_owned(),
        ..file.clone()
    };
    let mut services = Fake::on(System::Macos);
    services.files = Box::new(Moves(made.clone()));
    services.trash = Box::new(Moves(made.clone()));
    type Step = fn(&dyn Platform, &FileInfo) -> bool;
    let steps: [Step; 6] = [
        |platform, _| wait_for(platform.files().create(NEW, b"")).is_ok(),
        |platform, file| wait_for(platform.files().append(file, b"")).is_ok(),
        |platform, file| wait_for(platform.files().cut_end(file, b"")).is_ok(),
        |platform, file| wait_for(platform.files().rename(file, "b.txt")).is_ok(),
        |platform, file| wait_for(platform.trash().put(file)).is_ok(),
        |platform, file| wait_for(platform.trash().put_back(file, NEW)).is_ok(),
    ];
    let targets = vec![file.target(), path(NEW).target()];
    for (number, step) in steps.into_iter().enumerate() {
        Setup::open(targets.clone()).look(&services, |context| {
            let platform = context.platform();
            assert!(!steps[3](platform, &made), "{number}");
            assert!(step(platform, &file), "{number}");
            assert!(steps[3](platform, &made), "{number}");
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
    let vague = vec![file.target(), folder];
    let mut exact = vague.clone();
    exact.push(path(MADE).target());
    for step in steps {
        let mut services = Fake::on(System::Macos);
        services.files = Box::new(Moves(made.clone()));
        services.trash = Box::new(Moves(made.clone()));
        for (targets, opens) in [(vague.clone(), false), (exact.clone(), true)] {
            Setup {
                risk: Risk::Change,
                ..Setup::open(targets)
            }
            .look(&services, |context| {
                let platform = context.platform();
                assert!(step(platform, &file));
                let what = OpenTarget::Path(MADE.to_owned());
                assert_eq!(platform.apps().open(&what, None).passed(), opens);
                assert_eq!(platform.file_manager().reveal(MADE).passed(), opens);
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
    let call = |operation: &Operation| Context::new(operation, &services).call(Input::default());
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
