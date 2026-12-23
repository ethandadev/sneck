//! What each method of the guard needs, written down a second time, so that a
//! wrong word in one line of `action/guard.rs` does not go unnoticed.

use std::collections::BTreeSet;

use regex::Regex;
use sneck_contracts::action::{
    ActionSpec, AiUse, Caller, Context, Input, LinkKind, Operation, ReadSource, ResolvedCall, Risk,
    SendsHost, SendsTo, Target, TargetKind, Trigger, UncheckedCall,
};
use sneck_contracts::approval::ApprovalError;
use sneck_contracts::capability::{
    Answer, AppInfo, AwakeRequest, Bitmap, CapabilityError, ClipboardContents, CopyPrivacy, Drive,
    FileInfo, FileKind, Front, FullScreen, HotkeyId, IndexQuery, KeyCombo, Later, MayAsk,
    Notification, OpenTarget, OverFullScreen, OverlayMotion, OverlayRequest, Platform, ProcessInfo,
    Rect, RunningApp, Secret, SecretName, SessionEnd, SpeechRequest, StopHow, Themes, WindowInfo,
};
use sneck_contracts::names::{
    ActionId, AppId, DeviceName, ExtensionId, HostName, OperationId, RecordId,
};
use sneck_contracts::outbound::OutboundRequest;
use sneck_contracts::problem::Problem;
use sneck_contracts::storage::{Collection, RecordChange, Stored};
use sneck_contracts::system::{Permission, System};
use sneck_contracts::value::{Json, Timestamp};

use crate::harness::{Fake, after, model, wait_for, whole_hold};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    Nothing,
    Reads(ReadSource),
    /// Runs, whatever the risk.
    Shows,
    Changes,
    /// Changes, and the call names it.
    Opens,
    Destroys,
    Launcher,
}

use Need::{Changes, Destroys, Launcher, Nothing, Opens, Reads, Shows};
use ReadSource as From;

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
    app: AppId,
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
}

const LINK: &str = "mailto:ann@example.com";
const PATH: &str = "/tmp/a.txt";
const RECT: Rect = Rect {
    x: 0,
    y: 0,
    width: 1,
    height: 1,
};

fn things() -> Things {
    let running = RunningApp {
        app: AppInfo {
            id: AppId::fixed("com.example.notes"),
            name: "Notes".to_owned(),
            path: None,
        },
        process: 7,
        started_at: Timestamp(1),
        elevated: false,
    };
    Things {
        app: AppId::fixed("com.example.notes"),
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
        front: Front::default(),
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
    }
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
            $need,
            (|platform, $t| {
                let _: &Things = $t;
                platform.$part().$method($($given),*).passed()
            }) as Attempt,
        )),*]
    };
}

#[rustfmt::skip]
fn methods() -> impl IntoIterator<Item = (&'static str, Need, Attempt)> {
    methods! { |t|
        appearance.look() = Nothing;
        appearance.watch(Box::new(drop)) = Launcher;
        appearance.themes() = Nothing;
        appearance.set_themes(Themes { apps: None, system: None }) = Changes;
        apps.installed() = Reads(From::Apps);
        apps.running() = Reads(From::Apps);
        apps.launch(&t.app) = Changes;
        apps.open(&t.link, None) = Opens;
        apps.open(&t.path, None) = Opens;
        apps.quit(&t.running) = Changes;
        apps.processes(&t.running) = Reads(From::Apps);
        apps.force_quit(&t.running) = Destroys;
        apps.icon(&t.app, 16) = Nothing;
        audio_output.current() = Nothing;
        audio_output.set_volume(&t.device, 5) = Changes;
        audio_output.set_muted(&t.device, true) = Changes;
        clipboard.change() = Nothing;
        clipboard.read(MayAsk::No) = Reads(From::Clipboard);
        clipboard.write(ClipboardContents::default(), CopyPrivacy::Secret) = Changes;
        computer.details() = Reads(From::Computer);
        drives.external() = Nothing;
        drives.eject(&t.drive) = Changes;
        file_manager.front_folder(&t.front, MayAsk::No) = Reads(From::FileNames);
        file_manager.selected_files(&t.front, MayAsk::No) = Reads(From::FileNames);
        file_manager.reveal(PATH) = Opens;
        file_manager.restart() = Changes;
        files.info(PATH) = Reads(From::FileNames);
        files.list("/tmp") = Reads(From::FileNames);
        files.read(&t.file, 0, 1) = Reads(From::Files);
        files.create(PATH, b"") = Changes;
        files.append(&t.file, b"") = Changes;
        files.cut_end(&t.file, b"") = Changes;
        files.rename(&t.file, "b.txt") = Changes;
        hotkeys.register(&t.keys, Box::new(|| ())) = Launcher;
        hotkeys.unregister(HotkeyId(1)) = Launcher;
        lock.lock() = Changes;
        lock.state() = Nothing;
        login_item.state() = Nothing;
        login_item.set(true) = Launcher;
        microphone.defaults() = Nothing;
        microphone.set_volume(&t.device, 5) = Changes;
        microphone.set_muted(&t.device, true) = Changes;
        microphone.in_use() = Reads(From::Apps);
        microphone.watch(Box::new(drop)) = Launcher;
        network.state() = Reads(From::Network);
        notifications.show(notification()) = Shows;
        notifications.watch(Box::new(drop)) = Launcher;
        notifications.remove(&t.record) = Shows;
        overlays.show(overlay()) = Shows;
        overlays.close("parade") = Shows;
        paste.paste(&t.front, 1) = Changes;
        permissions.state(Permission::Clipboard, None) = Nothing;
        permissions.ask(Permission::Clipboard, None) = Launcher;
        ports.users(80) = Reads(From::Processes);
        power.stay_awake(AwakeRequest { keep_screen_on: true, longest: None }) = Changes;
        power.allow_sleep() = Changes;
        power.can_sleep() = Nothing;
        power.sleep() = Changes;
        power.watch(Box::new(drop)) = Launcher;
        power.end_session(SessionEnd::Restart) = Destroys;
        processes.info(7) = Reads(From::Processes);
        processes.load() = Reads(From::Processes);
        processes.stop(&t.process, StopHow::Ask) = Destroys;
        screen_capture.all_screens() = Reads(From::Screen);
        screen_capture.pick_area() = Reads(From::Screen);
        screen_capture.pick_color() = Reads(From::Screen);
        secrets.get(&SecretName::AiKey) = Launcher;
        secrets.set(&SecretName::AiKey, Secret(Vec::new())) = Launcher;
        secrets.delete(&SecretName::AiKey) = Launcher;
        selection.text(&t.front, MayAsk::No) = Reads(From::Selection);
        selection.text_by_copying(&t.front, MayAsk::No) = Reads(From::Selection);
        sounds.play(Vec::new()) = Shows;
        speech.voices() = Nothing;
        speech.speak(SpeechRequest { text: String::new(), voice: None }) = Shows;
        speech.set_paused(true) = Shows;
        speech.stop() = Shows;
        system_index.search(query(false), Default::default()) = Reads(From::FileNames);
        system_index.search(query(true), Default::default()) = Reads(From::Files);
        text_recognition.recognize(&t.bitmap) = Nothing;
        trash.summary() = Reads(From::FileNames);
        trash.empty() = Destroys;
        trash.put(&t.file) = Changes;
        trash.put_back(&t.file, PATH) = Changes;
        windows.front() = Reads(From::Apps);
        windows.list() = Reads(From::Apps);
        windows.focus(&t.window) = Changes;
        windows.place(&t.window, RECT) = Changes;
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
timeout_ms = 1000
state = "ready"
"#,
    )
    .unwrap()
}

fn operation(risk: Risk, reads: &[ReadSource]) -> Operation {
    let mut entry = entry();
    entry.operations[0].risk = risk;
    entry.operations[0].reads = reads.to_vec();
    Operation::of(&entry, &OperationId::fixed("run")).unwrap()
}

/// After the check and everything the person has to do.
fn started(operation: &Operation, call: ResolvedCall) -> UncheckedCall {
    let call = operation.check(&Caller::Person, Trigger::Enter, call);
    UncheckedCall::by_person(call.unwrap(), whole_hold(), Some(after(1))).unwrap()
}

/// Runs `look` with the context of `prepare` or, if it is `running`, of a call
/// that names the link and the path of `things`.
fn with_context<T>(operation: &Operation, running: bool, look: impl FnOnce(&Context) -> T) -> T {
    let services = Fake::on(System::Macos);
    let preparing = Context::new(operation, &services);
    if !running {
        return look(&preparing);
    }
    let mut call = preparing.call(Input::default());
    if operation.spec().risk != Risk::Read {
        call = call
            .target(Target::new(TargetKind::Link, LINK, LINK))
            .target(things().file.target());
    }
    look(&preparing.to_execute(&started(operation, call)))
}

/// Each risk, in `prepare` and while the call runs.
fn stages() -> impl Iterator<Item = (Risk, bool)> {
    [Risk::Read, Risk::Change, Risk::Destroy]
        .into_iter()
        .flat_map(|risk| [(risk, false), (risk, true)])
}

fn is_allowed(need: Need, risk: Risk, running: bool, reads: &[ReadSource]) -> bool {
    match need {
        Nothing => true,
        Reads(source) => reads.iter().any(|declared| covers(*declared, source)),
        Shows => running,
        Changes | Opens => running && risk != Risk::Read,
        Destroys => running && risk == Risk::Destroy,
        Launcher => false,
    }
}

#[test]
fn every_method_needs_what_its_line_says() {
    let things = things();
    for (name, need, attempt) in methods() {
        let mut declared = vec![Vec::new(), SOURCES.to_vec()];
        if let Reads(source) = need {
            declared.push(vec![source]);
            let others = SOURCES.into_iter().filter(|other| !covers(*other, source));
            declared.push(others.collect());
        }
        for reads in declared {
            for (risk, running) in stages() {
                let operation = operation(risk, &reads);
                let passed = with_context(&operation, running, |context| {
                    attempt(context.platform(), &things)
                });
                assert_eq!(
                    passed,
                    is_allowed(need, risk, running, &reads),
                    "{name} with {risk:?} and {reads:?}, running: {running}"
                );
            }
        }
    }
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

#[test]
fn every_collection_is_read_and_changed_only_as_the_entry_says() {
    let id = RecordId::fixed("r1");
    let put = |collection| RecordChange {
        collection,
        id: id.clone(),
        expected: None,
        body: Some(Json(1.into())),
    };
    for collection in Collection::ALL.iter().copied() {
        let read = match collection {
            Collection::Rates => Nothing,
            Collection::Clipboard => Reads(From::ClipboardHistory),
            _ => Reads(From::Saved),
        };
        let change = match collection {
            Collection::Rates | Collection::SearchHistory | Collection::WeatherPlaces => Shows,
            _ => Changes,
        };
        for reads in [
            vec![],
            vec![From::Saved],
            vec![From::ClipboardHistory],
            vec![From::Clipboard],
        ] {
            for (risk, running) in stages() {
                let operation = operation(risk, &reads);
                let is_allowed = |need| is_allowed(need, risk, running, &reads);
                with_context(&operation, running, |context| {
                    let records = context.services().records();
                    let which = format!("{collection:?}, {risk:?}, {running}, {reads:?}");
                    assert_eq!(saved(records.list(collection)), is_allowed(read), "{which}");
                    let one = records.get(collection, &id);
                    assert_eq!(saved(one), is_allowed(read), "{which}");
                    // One change that is refused stops those next to it.
                    let keeps = put(Collection::Rates);
                    for changes in [
                        vec![put(collection)],
                        vec![keeps.clone(), put(collection)],
                        vec![put(collection), keeps],
                    ] {
                        let changed = saved(records.change(changes));
                        assert_eq!(changed, is_allowed(change), "{which}");
                    }
                });
            }
        }
    }
}

/// A yes to one operation gives nothing to another, also if only the action
/// differs.
#[test]
fn a_call_opens_the_guard_only_for_its_own_operation() {
    let destroy = operation(Risk::Destroy, &[]);
    let mut elsewhere = entry();
    elsewhere.id = ActionId::fixed("bystander");
    elsewhere.operations[0].risk = Risk::Destroy;
    let bystander = Operation::of(&elsewhere, &OperationId::fixed("run")).unwrap();
    let empties = |operation: &Operation| {
        let services = Fake::on(System::Macos);
        let call = Context::new(&destroy, &services)
            .call(Input::default())
            .target(Target::new(TargetKind::Trash, "trash", "The Trash"));
        let context = Context::new(operation, &services).to_execute(&started(&destroy, call));
        context.platform().trash().empty().passed()
    };
    assert!(empties(&destroy));
    assert!(!empties(&bystander));
}

#[test]
fn a_path_opens_only_if_the_call_names_it_and_it_is_here() {
    let services = Fake::on(System::Macos);
    let operation = operation(Risk::Change, &SOURCES);
    let opens = |(kind, id): (TargetKind, &str), path: &str| {
        let call = Context::new(&operation, &services)
            .call(Input::default())
            .target(Target::new(kind, id, id));
        let context = Context::new(&operation, &services).to_execute(&started(&operation, call));
        let platform = context.platform();
        let what = OpenTarget::Path(path.to_owned());
        let opened = platform.apps().open(&what, None).passed();
        assert_eq!(platform.file_manager().reveal(path).passed(), opened);
        opened
    };
    assert!(opens((TargetKind::File, PATH), PATH));
    assert!(opens((TargetKind::Folder, "/tmp"), "/tmp"));
    assert!(!opens((TargetKind::File, "/tmp/other.app"), PATH));
    assert!(!opens((TargetKind::Folder, "/tmp"), PATH));
    assert!(!opens((TargetKind::Record, PATH), PATH));
    for network in [
        r"\\evil.example\share\x",
        "//evil.example/x",
        "/net/evil.example/x",
    ] {
        assert!(!opens((TargetKind::File, network), network), "{network}");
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
    let cloud = HostName::fixed("api.example.com");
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
        assert!(!allowed(call, &private, Some(&cloud)));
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
    let sends = |context: &Context, host| {
        let answer = wait_for(context.services().outbound().send(OutboundRequest {
            host,
            path: "/".to_owned(),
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
    assert!(!sends(&preparing, HostName::fixed("example.com")));
    for (call, host, sent) in [
        (sending(), "example.com", true),
        (sending(), "evil.example", false),
        (quiet(), "example.com", false),
    ] {
        let running = preparing.to_execute(&started(&operation, call));
        assert_eq!(sends(&running, HostName::fixed(host)), sent, "{host}");
    }
    let check = |call| operation.check(&Caller::Person, Trigger::Typing, call);
    assert!(check(quiet()).is_ok());
    assert!(check(sending()).is_err());
}
