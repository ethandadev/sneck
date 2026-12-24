use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::handler::{ScreenSink, Services};
use super::{Caller, CheckedCall, OperationSpec, ReadSource, Risk, Target, TargetKind, Trigger};
use crate::capability::{
    Answer, AppInfo, Appearance, Apps, AudioOutput, AwakeRequest, Bitmap, CapabilityError,
    Clipboard, ClipboardContents, CloseResult, Computer, ComputerDetails, Copied, CopiedSelection,
    CopyPrivacy, Drive, Drives, FileInfo, FileManager, Files, Front, FrontFolder, HotkeyId,
    Hotkeys, IndexHits, IndexQuery, KeyCombo, Later, Lock, LockState, LoginItem, LoginItemState,
    Look, MayAsk, Microphone, MicrophoneUse, Missing, NetworkDetails, NetworkState, Notification,
    NotificationAnswer, Notifications, OnPress, OpenTarget, OverlayRequest, Overlays, Paste,
    PasteResult, PermissionState, Permissions, Picked, PickedColor, Platform, PortUse, Ports,
    Power, PowerEvent, ProcessInfo, ProcessLoad, Processes, RecognizedText, Rect, RunningApp,
    Screen, ScreenCapture, Secret, SecretName, SecretStore, Selected, Selection, SessionEnd,
    SleepStart, SoundDevice, Sounds, Speech, SpeechRequest, StopHow, SystemIndex, TextRecognition,
    Themes, Trash, TrashSummary, Voice, WindowInfo, Windows, is_link_file, is_local_path,
};
use crate::clock::Clock;
use crate::names::{AppId, DeviceName, RecordId};
use crate::outbound::{Outbound, OutboundRequest, OutboundResponse};
use crate::problem::Problem;
use crate::random::{Chance, SecureRandom};
use crate::settings::{AnySetting, Reading, SettingsReader};
use crate::storage::{Collection, Keep, Record, RecordChange, Records, StoreError, Stored};
use crate::system::{Permission, System};
use crate::task::{BoxFuture, Cancellation};
use crate::value::Json;

/// Everything an operation can reach, held to its entry in the catalog and to
/// the call that may run. The person decides by these two, so code that does
/// more than they say gets `Blocked` and never a silent yes.
pub(super) struct Guard<'a> {
    pub services: &'a dyn Services,
    pub spec: &'a OperationSpec,
    pub caller: Caller,
    pub trigger: Trigger,
    pub front: Front,
    /// Nothing in `prepare`, where nothing may change and nothing may be sent.
    pub running: Option<Running>,
}

/// The call that `execute` got.
pub(super) struct Running {
    pub call: CheckedCall,
    /// Set by `recheck`. Until then this call may only look.
    pub opened: Arc<AtomicBool>,
    /// The files that it made, moved or changed so far. It may write to them,
    /// rename them and put them in the trash, although the person never saw them,
    /// because each came out of one that it may touch. It may not open them.
    pub made: Mutex<Vec<Target>>,
}

/// What a method does.
enum Need<'a> {
    /// Answers with nothing private and changes nothing.
    Nothing,
    /// The entry has to name this source, and while a call runs, the call too.
    Reads(ReadSource),
    /// Reads, and takes over the screen for it or lets the system ask for a
    /// permission. That needs a person who just pressed something.
    Interrupts(ReadSource),
    /// Sends a copy command to another app. It is the one thing of this kind that
    /// `prepare` may do, when a person pressed Enter, because many apps tell
    /// nothing about a selection otherwise.
    Copies,
    /// Shows or plays something, or keeps what was downloaded, which risk `read`
    /// may do too.
    Shows,
    /// Adds what the person did or picked, for the next time. Risk `read` may do
    /// that too, but not for a model.
    Keeps,
    /// Changes or destroys, as the risk says, and the call names all of this.
    Acts(Risk, Vec<Thing<'a>>),
    /// Belongs to the launcher itself. No operation has a use for it.
    Launcher,
}

/// Something that a method acts on, and how the call has to name it.
enum Thing<'a> {
    /// By this target, with the same facts, or as a file that the call made.
    Same(Target),
    /// By this id, for a method that knows no facts.
    Named(TargetKind, String),
    /// As anything of this kind, for a method that does not say what it acts on.
    Any(TargetKind),
    /// By its full path, and it is on this computer.
    Path(&'a str),
    /// The same for something that opens. A model gets no file whose target
    /// nobody sees.
    Opened(&'a str),
    /// By the full path that it will have, or by the folder it goes into.
    New(&'a str),
    /// A file that is named or that the call made, and gets this name in the
    /// same folder.
    Renamed(&'a FileInfo, &'a str),
    /// Not at all, because the system does not say what it is.
    Unknown,
}

use Thing::{Any, Named, New, Opened, Path, Renamed, Same, Unknown};

impl<'a> Need<'a> {
    fn reads(source: ReadSource, may_ask: MayAsk) -> Self {
        match may_ask {
            MayAsk::Yes => Self::Interrupts(source),
            MayAsk::No => Self::Reads(source),
        }
    }

    fn copies(may_ask: MayAsk) -> Self {
        match may_ask {
            MayAsk::Yes => Self::Interrupts(ReadSource::Selection),
            MayAsk::No => Self::Copies,
        }
    }

    fn changes(things: impl Into<Vec<Thing<'a>>>) -> Self {
        Self::Acts(Risk::Change, things.into())
    }

    fn destroys(things: impl Into<Vec<Thing<'a>>>) -> Self {
        Self::Acts(Risk::Destroy, things.into())
    }

    fn opens(what: &'a OpenTarget, with: Option<&AppId>) -> Self {
        let mut things = vec![match what {
            OpenTarget::Link(link) => Named(TargetKind::Link, link.clone()),
            OpenTarget::Path(path) => Opened(path),
        }];
        things.extend(with.map(app));
        Self::changes(things)
    }
}

fn app(id: &AppId) -> Thing<'static> {
    Named(TargetKind::App, id.to_string())
}

fn device(id: &DeviceName) -> Thing<'static> {
    Named(TargetKind::Device, id.to_string())
}

impl Running {
    fn notes(&self, source: ReadSource) -> bool {
        let mut notes = self.call.reads.iter();
        notes.any(|note| note.from.covers(source))
    }

    fn names(&self, thing: &Thing) -> bool {
        let any = |fits: &dyn Fn(&Target) -> bool| self.call.targets.iter().any(fits);
        let named = |kind, id: &str| any(&|target| target.kind == kind && target.id == id);
        let same = |thing: &Target| {
            let is_it = |target: &Target| {
                (target.kind, &target.id, &target.facts) == (thing.kind, &thing.id, &thing.facts)
            };
            let made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
            any(&is_it) || made.iter().any(is_it)
        };
        match thing {
            Same(target) => same(target),
            Named(kind, id) => named(*kind, id),
            Any(kind) => any(&|target| target.kind == *kind),
            Opened(path) if is_link_file(path) && *self.call.caller() != Caller::Person => false,
            Path(path) | Opened(path) => {
                is_local_path(path)
                    && (named(TargetKind::File, path) || named(TargetKind::Folder, path))
            }
            New(path) => {
                let is_its_folder = |target: &Target| {
                    target.kind == TargetKind::Folder
                        && target.id.trim_end_matches(['/', '\\']) == folder_of(path)
                };
                is_local_path(path) && (named(TargetKind::File, path) || any(&is_its_folder))
            }
            Renamed(file, name) => {
                let is_plain = !name.is_empty() && !name.contains(['/', '\\']);
                let path = format!("{}/{name}", folder_of(&file.path));
                same(&file.target()) && is_plain && is_local_path(&path)
            }
            Unknown => false,
        }
    }
}

/// Without the slash at its end.
fn folder_of(path: &str) -> &str {
    path.rsplit_once(['/', '\\'])
        .map_or("", |(folder, _)| folder)
}

impl Guard<'_> {
    /// The running call, once its targets were looked at again.
    fn open(&self) -> Option<&Running> {
        self.running
            .as_ref()
            .filter(|running| running.opened.load(Ordering::Acquire))
    }

    fn may_read(&self, source: ReadSource) -> bool {
        self.declares(source) && self.running.as_ref().is_none_or(|call| call.notes(source))
    }

    fn declares(&self, source: ReadSource) -> bool {
        self.spec.reads.iter().any(|from| from.covers(source))
    }

    fn allows(&self, need: &Need) -> bool {
        let pressed = self.trigger == Trigger::Enter;
        match need {
            Need::Nothing => true,
            Need::Reads(source) => self.may_read(*source),
            Need::Interrupts(source) => self.may_read(*source) && pressed && self.open().is_some(),
            Need::Copies => {
                let for_the_input = self.running.is_none() && self.caller == Caller::Person;
                self.may_read(ReadSource::Selection)
                    && pressed
                    && (for_the_input || self.open().is_some())
            }
            Need::Shows => self.open().is_some(),
            Need::Keeps => self
                .open()
                .is_some_and(|open| self.caller == Caller::Person || open.call.risk > Risk::Read),
            Need::Acts(risk, things) => self.open().is_some_and(|running| {
                running.call.risk >= *risk && things.iter().all(|thing| running.names(thing))
            }),
            Need::Launcher => false,
        }
    }

    fn refusal(&self, need: &Need) -> String {
        let what = match need {
            Need::Reads(source) | Need::Interrupts(source) if !self.may_read(*source) => {
                let why = match self.declares(*source) {
                    true => ", which its call does not say",
                    false => "",
                };
                return format!("{} may not read {source:?}{why}", self.spec.id);
            }
            Need::Nothing | Need::Reads(_) => "do this".to_owned(),
            Need::Interrupts(source) => format!("interrupt the person to read {source:?}"),
            Need::Copies => "copy in another app".to_owned(),
            Need::Shows => "show anything".to_owned(),
            Need::Keeps => "add this to what is saved".to_owned(),
            Need::Acts(Risk::Destroy, _) => "destroy what its call does not name".to_owned(),
            Need::Acts(..) => "change what its call does not name".to_owned(),
            Need::Launcher => "do what is left to the launcher".to_owned(),
        };
        let step = match self.running {
            None => " in prepare",
            Some(_) if self.open().is_none() => " before recheck",
            Some(_) => "",
        };
        format!("{} may not {what}{step}", self.spec.id)
    }

    pub(super) fn front(&self) -> Answer<&Front> {
        let need = Need::Reads(ReadSource::Apps);
        if self.allows(&need) {
            Ok(&self.front)
        } else {
            Refuse::refuse(self.refusal(&need))
        }
    }

    /// Lets the running call go on with a file that it just made or changed.
    fn goes_on_with<'a, T>(&'a self, answer: Later<'a, T>) -> Later<'a, T>
    where
        T: Clone + Into<Option<FileInfo>> + Send + 'a,
    {
        Box::pin(async move {
            let file = answer.await?;
            if let (Some(running), Some(file)) = (&self.running, file.clone().into()) {
                let mut made = running.made.lock().unwrap_or_else(PoisonError::into_inner);
                made.push(file.target());
            }
            Ok(file)
        })
    }
}

trait Refuse {
    fn refuse(message: String) -> Self;
}

impl<T> Refuse for Answer<T> {
    fn refuse(message: String) -> Self {
        Err(CapabilityError::Blocked(message))
    }
}

impl<'a, T: Send + 'a> Refuse for Later<'a, T> {
    fn refuse(message: String) -> Self {
        Box::pin(std::future::ready(Err(CapabilityError::Blocked(message))))
    }
}

/// One line for each method of each capability: what it is and what it needs.
/// Clippy refuses a method without a line, because it would answer
/// `Unsupported` to every action. A name at the end of a line is a method of
/// the guard that the answer goes through.
macro_rules! guard {
    ($($trait:ident $part:ident {
        $($method:ident($($name:ident: $type:ty),*) -> $answer:ty = $need:expr $(, $then:ident)?;)*
    })*) => {
        #[deny(clippy::missing_trait_methods)]
        impl Platform for Guard<'_> {
            fn system(&self) -> System {
                self.services.platform().system()
            }

            fn version(&self) -> (u32, u32) {
                self.services.platform().version()
            }

            $(fn $part(&self) -> &dyn $trait {
                self
            })*
        }

        $(#[deny(clippy::missing_trait_methods)]
        #[allow(clippy::needless_lifetimes, reason = "one line shape for all methods")]
        impl $trait for Guard<'_> {$(
            fn $method<'a>(&'a self, $($name: $type),*) -> $answer {
                let need = $need;
                if !self.allows(&need) {
                    return Refuse::refuse(self.refusal(&need));
                }
                let answer = self.services.platform().$part().$method($($name),*);
                $(let answer = self.$then(answer);)?
                answer
            }
        )*})*
    };
}

guard! {
    Appearance appearance {
        look() -> Answer<Look> = Need::Nothing;
        watch(on_change: Box<dyn Fn(Look) + Send + Sync>) -> Answer<()> = Need::Launcher;
        themes() -> Later<'a, Themes> = Need::Nothing;
        set_themes(themes: Themes) -> Later<'a, ()> = Need::changes([Named(TargetKind::Setting, Themes::ID.to_owned())]);
    }
    Apps apps {
        installed() -> Later<'a, Vec<AppInfo>> = Need::Reads(ReadSource::Apps);
        running() -> Later<'a, Vec<RunningApp>> = Need::Reads(ReadSource::Apps);
        launch(id: &'a AppId) -> Later<'a, ()> = Need::changes([app(id)]);
        open(what: &'a OpenTarget, with: Option<&'a AppId>) -> Later<'a, ()> = Need::opens(what, with);
        usual_for(what: &'a OpenTarget) -> Later<'a, Option<AppInfo>> = Need::Reads(ReadSource::Apps);
        that_open(what: &'a OpenTarget) -> Later<'a, Vec<AppInfo>> = Need::Reads(ReadSource::Apps);
        quit(app: &'a RunningApp) -> Later<'a, CloseResult> = Need::changes([Same(app.target())]);
        processes(app: &'a RunningApp) -> Later<'a, Vec<ProcessInfo>> = Need::Reads(ReadSource::Apps);
        force_quit(app: &'a RunningApp) -> Later<'a, CloseResult> = Need::destroys([Same(app.target())]);
        icon(app: &'a AppId, pixels: u32) -> Later<'a, Vec<u8>> = Need::Nothing;
    }
    AudioOutput audio_output {
        current() -> Later<'a, SoundDevice> = Need::Reads(ReadSource::Computer);
        set_volume(id: &'a DeviceName, volume: u8) -> Later<'a, SoundDevice> = Need::changes([device(id)]);
        set_muted(id: &'a DeviceName, muted: bool) -> Later<'a, SoundDevice> = Need::changes([device(id)]);
    }
    Clipboard clipboard {
        change() -> Answer<u64> = Need::Nothing;
        read(may_ask: MayAsk) -> Later<'a, Copied> = Need::reads(ReadSource::Clipboard, may_ask);
        write(contents: ClipboardContents, privacy: CopyPrivacy) -> Later<'a, u64> = Need::changes([Any(TargetKind::Clipboard)]);
    }
    Computer computer {
        details() -> Later<'a, ComputerDetails> = Need::Reads(ReadSource::Computer);
    }
    Drives drives {
        external() -> Later<'a, Vec<Drive>> = Need::Reads(ReadSource::Computer);
        eject(drive: &'a Drive) -> Later<'a, ()> = Need::changes([Same(drive.target())]);
    }
    FileManager file_manager {
        front_folder(front: &'a Front, may_ask: MayAsk) -> Later<'a, FrontFolder> = Need::reads(ReadSource::FileNames, may_ask);
        desktop() -> Later<'a, String> = Need::Reads(ReadSource::FileNames);
        selected_files(front: &'a Front, may_ask: MayAsk) -> Later<'a, Vec<String>> = Need::reads(ReadSource::FileNames, may_ask);
        reveal(path: &'a str) -> Later<'a, ()> = Need::changes([Path(path)]);
        restart() -> Later<'a, ()> = Need::destroys([Any(TargetKind::App)]);
    }
    Files files {
        info(path: &'a str) -> Later<'a, Option<FileInfo>> = Need::Reads(ReadSource::FileNames);
        list(folder: &'a str) -> Later<'a, Vec<FileInfo>> = Need::Reads(ReadSource::FileNames);
        read(file: &'a FileInfo, start: u64, longest: u32) -> Later<'a, Vec<u8>> = Need::Reads(ReadSource::Files);
        create(path: &'a str, contents: &'a [u8]) -> Later<'a, FileInfo> = Need::changes([New(path)]), goes_on_with;
        append(file: &'a FileInfo, contents: &'a [u8]) -> Later<'a, FileInfo> = Need::changes([Same(file.target())]), goes_on_with;
        cut_end(file: &'a FileInfo, ending: &'a [u8]) -> Later<'a, FileInfo> = Need::changes([Same(file.target())]), goes_on_with;
        rename(file: &'a FileInfo, name: &'a str) -> Later<'a, FileInfo> = Need::changes([Renamed(file, name)]), goes_on_with;
    }
    Hotkeys hotkeys {
        register(keys: &'a KeyCombo, on_press: OnPress) -> Later<'a, HotkeyId> = Need::Launcher;
        unregister(id: HotkeyId) -> Later<'a, ()> = Need::Launcher;
    }
    Lock lock {
        lock() -> Later<'a, ()> = Need::changes([Any(TargetKind::Computer)]);
        state() -> Later<'a, LockState> = Need::Nothing;
    }
    LoginItem login_item {
        state() -> Later<'a, LoginItemState> = Need::Nothing;
        set(on: bool) -> Later<'a, LoginItemState> = Need::Launcher;
    }
    Microphone microphone {
        defaults() -> Later<'a, Vec<SoundDevice>> = Need::Reads(ReadSource::Computer);
        set_volume(id: &'a DeviceName, volume: u8) -> Later<'a, SoundDevice> = Need::changes([device(id)]);
        set_muted(id: &'a DeviceName, muted: bool) -> Later<'a, SoundDevice> = Need::changes([device(id)]);
        in_use() -> Later<'a, Vec<MicrophoneUse>> = Need::Reads(ReadSource::Apps);
        watch(on_change: Box<dyn Fn(Vec<SoundDevice>) + Send + Sync>) -> Answer<()> = Need::Launcher;
    }
    NetworkDetails network {
        state() -> Later<'a, NetworkState> = Need::Reads(ReadSource::Network);
    }
    Notifications notifications {
        show(notification: Notification) -> Later<'a, ()> = Need::Shows;
        watch(on_answer: Box<dyn Fn(NotificationAnswer) + Send + Sync>) -> Answer<()> = Need::Launcher;
        remove(id: &'a RecordId) -> Later<'a, ()> = Need::Shows;
    }
    Overlays overlays {
        show(overlay: OverlayRequest) -> Later<'a, ()> = Need::Shows;
        close(drawing: &'a str) -> Later<'a, ()> = Need::Shows;
    }
    Paste paste {
        paste(into: &'a Front, clipboard: u64) -> Later<'a, PasteResult> = Need::changes([into.app.as_ref().map_or(Unknown, |app| Same(app.target()))]);
    }
    Permissions permissions {
        state(permission: Permission, app: Option<&'a AppInfo>) -> Later<'a, PermissionState> = Need::Nothing;
        ask(permission: Permission, app: Option<&'a AppInfo>) -> Later<'a, ()> = Need::Launcher;
    }
    Ports ports {
        users(port: u16) -> Later<'a, Vec<PortUse>> = Need::Reads(ReadSource::Processes);
    }
    Power power {
        stay_awake(request: AwakeRequest) -> Later<'a, ()> = Need::changes([Any(TargetKind::Computer)]);
        allow_sleep() -> Later<'a, ()> = Need::changes([Any(TargetKind::Computer)]);
        can_sleep() -> Later<'a, bool> = Need::Nothing;
        sleep() -> Later<'a, SleepStart> = Need::changes([Any(TargetKind::Computer)]);
        watch(on_event: Box<dyn Fn(PowerEvent) + Send + Sync>) -> Answer<()> = Need::Launcher;
        end_session(how: SessionEnd) -> Later<'a, ()> = Need::destroys([Any(TargetKind::Computer)]);
    }
    Processes processes {
        info(id: u32) -> Later<'a, Option<ProcessInfo>> = Need::Reads(ReadSource::Processes);
        load() -> Later<'a, Vec<ProcessLoad>> = Need::Reads(ReadSource::Processes);
        stop(process: &'a ProcessInfo, how: StopHow) -> Later<'a, CloseResult> = Need::destroys([Same(process.target())]);
    }
    ScreenCapture screen_capture {
        all_screens() -> Later<'a, Vec<(Screen, Bitmap)>> = Need::Reads(ReadSource::Screen);
        pick_area() -> Later<'a, Picked<(Rect, Bitmap)>> = Need::Interrupts(ReadSource::Screen);
        pick_color() -> Later<'a, Picked<PickedColor>> = Need::Interrupts(ReadSource::Screen);
    }
    SecretStore secrets {
        get(name: &'a SecretName) -> Later<'a, Option<Secret>> = Need::Launcher;
        set(name: &'a SecretName, secret: Secret) -> Later<'a, ()> = Need::Launcher;
        delete(name: &'a SecretName) -> Later<'a, ()> = Need::Launcher;
    }
    Selection selection {
        text(from: &'a Front, may_ask: MayAsk) -> Later<'a, Selected> = Need::reads(ReadSource::Selection, may_ask);
        text_by_copying(from: &'a Front, may_ask: MayAsk) -> Later<'a, CopiedSelection> = Need::copies(may_ask);
    }
    Sounds sounds {
        play(samples: Vec<f32>) -> Later<'a, ()> = Need::Shows;
    }
    Speech speech {
        voices() -> Later<'a, Vec<Voice>> = Need::Nothing;
        speak(request: SpeechRequest) -> Later<'a, ()> = Need::Shows;
        set_paused(paused: bool) -> Later<'a, ()> = Need::Shows;
        stop() -> Later<'a, ()> = Need::Shows;
    }
    SystemIndex system_index {
        search(query: IndexQuery, cancel: Cancellation) -> Later<'a, IndexHits> = Need::Reads(if query.contents { ReadSource::Files } else { ReadSource::FileNames });
    }
    TextRecognition text_recognition {
        recognize(image: &'a Bitmap) -> Later<'a, RecognizedText> = Need::Nothing;
    }
    Trash trash {
        summary() -> Later<'a, TrashSummary> = Need::Reads(ReadSource::FileNames);
        empty() -> Later<'a, ()> = Need::destroys([Any(TargetKind::Trash)]);
        put(file: &'a FileInfo) -> Later<'a, Option<FileInfo>> = Need::changes([Same(file.target())]), goes_on_with;
        put_back(file: &'a FileInfo, to: &'a str) -> Later<'a, FileInfo> = Need::changes([Same(file.target()), New(to)]), goes_on_with;
    }
    Windows windows {
        front() -> Later<'a, Front> = Need::Reads(ReadSource::Apps);
        list() -> Later<'a, Vec<WindowInfo>> = Need::Reads(ReadSource::Apps);
        focus(window: &'a WindowInfo) -> Later<'a, ()> = Need::changes([Same(window.target())]);
        place(window: &'a WindowInfo, frame: Rect) -> Later<'a, Rect> = Need::changes([Same(window.target())]);
        screens() -> Later<'a, Vec<Screen>> = Need::Nothing;
    }
}

#[deny(clippy::missing_trait_methods)]
impl Services for Guard<'_> {
    fn platform(&self) -> &dyn Platform {
        self
    }

    fn clock(&self) -> &dyn Clock {
        self.services.clock()
    }

    fn chance(&self) -> &dyn Chance {
        self.services.chance()
    }

    fn secure_random(&self) -> &dyn SecureRandom {
        self.services.secure_random()
    }

    fn outbound(&self) -> &dyn Outbound {
        self
    }

    fn records(&self) -> &dyn Records {
        self
    }

    fn settings(&self) -> &dyn SettingsReader {
        self
    }

    fn screen(&self) -> &dyn ScreenSink {
        match self.open() {
            None => &Missing,
            Some(_) => self.services.screen(),
        }
    }
}

impl Outbound for Guard<'_> {
    fn send(&self, request: OutboundRequest) -> BoxFuture<'_, Result<OutboundResponse, Problem>> {
        let to = request.host.clone().into();
        let mut allowed = self.open().into_iter().flat_map(|open| &open.call.sends);
        let message = if !allowed.any(|outgoing| outgoing.to == to) {
            format!("{} may not send anything to {to}", self.spec.id)
        } else if !request.stays_with_its_host() {
            format!("{} built a request that could go elsewhere", self.spec.id)
        } else {
            return self.services.outbound().send(request);
        };
        Box::pin(std::future::ready(Err(
            CapabilityError::Blocked(message).into()
        )))
    }
}

impl SettingsReader for Guard<'_> {
    fn read(&self, setting: &dyn AnySetting) -> Answer<Reading<Json>> {
        let need = Need::Reads(ReadSource::Saved);
        if self.allows(&need) {
            self.services.settings().read(setting)
        } else {
            Refuse::refuse(self.refusal(&need))
        }
    }
}

fn to_look_at(collection: Collection) -> Need<'static> {
    match collection {
        Collection::Journal
        | Collection::Chats
        | Collection::ExtensionData
        | Collection::NetworkLog => Need::Launcher,
        Collection::Rates => Need::Nothing,
        Collection::Clipboard => Need::Reads(ReadSource::ClipboardHistory),
        _ => Need::Reads(ReadSource::Saved),
    }
}

fn to_change(change: &RecordChange) -> Need<'static> {
    // The store refuses it if there is one after all.
    let is_new = change.expected == Some(0);
    let mut record = Vec::new();
    if change.collection.rules().keep == Keep::UntilDeleted && !is_new {
        let target = Record::target_of(change.collection, &change.id);
        record.push(match change.expected {
            Some(version) => Same(target.fact("version", version)),
            None => Named(target.kind, target.id),
        });
    }
    match (change.collection, &change.body) {
        (
            Collection::Journal
            | Collection::Chats
            | Collection::ExtensionData
            | Collection::NetworkLog,
            _,
        ) => Need::Launcher,
        (Collection::Rates | Collection::Weather, Some(_)) => Need::Shows,
        (Collection::SearchHistory | Collection::WeatherPlaces, Some(_)) if is_new => Need::Keeps,
        (Collection::Clipboard, Some(_)) if is_new => Need::changes(record),
        // Nothing brings back what was there.
        (Collection::Clipboard | Collection::SearchHistory, _) => Need::destroys(record),
        _ => Need::changes(record),
    }
}

impl Guard<'_> {
    fn stored<'a, T: Send + 'a>(
        &'a self,
        need: Need,
        answer: impl FnOnce(&'a dyn Records) -> Stored<'a, T>,
    ) -> Stored<'a, T> {
        if self.allows(&need) {
            answer(self.services.records())
        } else {
            let message = self.refusal(&need);
            Box::pin(std::future::ready(Err(StoreError::Failed { message })))
        }
    }
}

impl Records for Guard<'_> {
    fn get<'a>(&'a self, collection: Collection, id: &'a RecordId) -> Stored<'a, Option<Record>> {
        self.stored(to_look_at(collection), |records| {
            records.get(collection, id)
        })
    }

    fn list(&self, collection: Collection) -> Stored<'_, Vec<Record>> {
        self.stored(to_look_at(collection), |records| records.list(collection))
    }

    fn change(&self, changes: Vec<RecordChange>) -> Stored<'_, Vec<u64>> {
        let refused = changes
            .iter()
            .map(to_change)
            .find(|need| !self.allows(need));
        self.stored(refused.unwrap_or(Need::Nothing), |records| {
            records.change(changes)
        })
    }
}
