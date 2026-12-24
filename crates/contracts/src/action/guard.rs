use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::handler::{ScreenSink, Services};
use super::{
    Caller, CheckedCall, LinkKind, OperationSpec, ReadSource, Risk, Target, TargetKind, Trigger,
};
use crate::capability::{
    Answer, AppInfo, Appearance, Apps, AudioOutput, AwakeRequest, Bitmap, CapabilityError,
    Clipboard, ClipboardContents, CloseResult, Computer, ComputerDetails, Copied, CopiedSelection,
    CopyPrivacy, Drive, Drives, FileInfo, FileManager, Files, Front, FrontFolder, HotkeyId,
    Hotkeys, IndexHits, IndexQuery, KeyCombo, Later, Lock, LockState, LoginItem, LoginItemState,
    Look, MayAsk, Microphone, MicrophoneUse, Missing, NetworkDetails, NetworkState, Notification,
    NotificationAnswer, Notifications, OnPress, OpenTarget, OverlayRequest, Overlays, Paste,
    PasteResult, PermissionState, Permissions, Picked, PickedColor, Platform, PortUse, Ports,
    Power, PowerEvent, ProcessInfo, ProcessLoad, Processes, RecognizedText, Rect, Region,
    RegionDetails, RunningApp, Screen, ScreenCapture, Secret, SecretName, SecretStore, Selected,
    Selection, SessionEnd, SleepStart, SoundDevice, Sounds, Speech, SpeechRequest, StopHow,
    SystemIndex, TextRecognition, Themes, Trash, TrashSummary, Voice, WindowInfo, Windows,
    is_local_path, is_moment_name,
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
    pub waited: Mutex<Waited>,
}

/// The time in methods that take as long as somebody else needs.
#[derive(Default)]
pub(super) struct Waited {
    over: Duration,
    /// How many of them run right now, and since when at least one does.
    now: u32,
    since: Duration,
}

/// Counts from here until it is dropped, also when nobody asks for the answer
/// any more.
struct Wait<'g> {
    waited: &'g Mutex<Waited>,
    clock: &'g dyn Clock,
}

impl<'g> Wait<'g> {
    fn start(waited: &'g Mutex<Waited>, clock: &'g dyn Clock) -> Self {
        let mut all = waited.lock().unwrap_or_else(PoisonError::into_inner);
        if all.now == 0 {
            all.since = clock.elapsed();
        }
        all.now += 1;
        Self { waited, clock }
    }
}

impl Drop for Wait<'_> {
    fn drop(&mut self) {
        let mut all = self.waited.lock().unwrap_or_else(PoisonError::into_inner);
        all.now -= 1;
        if all.now == 0 {
            let took = self.clock.elapsed().saturating_sub(all.since);
            all.over += took;
        }
    }
}

const ELSEWHERE: &str = "touch anything that is not on this computer";

/// The call that `execute` got.
pub(super) struct Running {
    pub call: CheckedCall,
    /// Set by `recheck`. Until then this call may only look.
    pub opened: Arc<AtomicBool>,
    /// The files that it made, moved or changed so far. It may write to them,
    /// rename them and put them in the trash, although the person never saw them,
    /// because each came out of one that it may touch. It may not open them.
    pub made: Mutex<Vec<Made>>,
}

pub(super) struct Made {
    now: Target,
    /// The target of the call that it was before, or nothing for a new file.
    from: Option<Target>,
}

/// What a method does.
enum Need<'a> {
    /// Answers with nothing private and changes nothing.
    Nothing,
    /// The entry has to name this source, and while a call runs, the call too.
    Reads(ReadSource),
    /// The same, and it asks the system about these paths, so they are on this
    /// computer.
    ReadsAt(ReadSource, Vec<&'a str>),
    /// Asks the system about a link that `LinkKind::of` refuses, which can be a
    /// path or lead to a server.
    AsksAboutNoLink,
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
    /// By this target, with the same facts.
    Same(Target),
    /// The same for a file, or it is one that the call made.
    File(&'a FileInfo),
    /// By this id, for a method that knows no facts.
    Named(TargetKind, String),
    /// As anything of this kind, for a method that does not say what it acts on.
    Any(TargetKind),
    /// By its full path, and it is on this computer.
    Path(&'a str),
    /// The same for something that opens, and the call says so.
    Opened(&'a str),
    /// By the full path that it will have, or by the folder it goes into.
    New(&'a str),
    /// This file, together with the name that it gets in the same folder.
    Renamed(&'a FileInfo, &'a str),
    /// Not at all, but this path goes along, so it is on this computer.
    Along(&'a str),
    /// Not at all, because the system does not say what it is.
    Unknown,
}

use Thing::{Along, Any, File, Named, New, Opened, Path, Renamed, Same, Unknown};

impl<'a> Need<'a> {
    /// Asks about a file, a folder or a link.
    fn asks_about(source: ReadSource, what: &'a OpenTarget) -> Self {
        match what {
            OpenTarget::Link(link) if LinkKind::of(link).is_none() => Self::AsksAboutNoLink,
            OpenTarget::Link(_) => Self::Reads(source),
            OpenTarget::Path(path) => Self::ReadsAt(source, vec![path]),
        }
    }

    fn searches(query: &'a IndexQuery) -> Self {
        let source = match query.contents {
            true => ReadSource::Files,
            false => ReadSource::FileNames,
        };
        Self::ReadsAt(source, query.folders.iter().map(String::as_str).collect())
    }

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

    fn puts_on_the_clipboard(contents: &'a ClipboardContents) -> Self {
        let mut things = vec![Any(TargetKind::Clipboard)];
        things.extend(contents.files.iter().map(|path| Along(path)));
        Self::changes(things)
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

    /// The target of the call that this file is or came from, or `Made::from` if
    /// the call made it. Nothing for a file that it has no part in.
    fn origin(&self, file: &FileInfo) -> Option<Option<Target>> {
        let file = file.target();
        if let Some(named) = self.call.targets.iter().find(|target| target.is(&file)) {
            return Some(Some(named.clone()));
        }
        let made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        let found = made.iter().find(|made| made.now.is(&file));
        found.map(|made| made.from.clone())
    }

    fn names(&self, thing: &Thing) -> bool {
        let any = |fits: &dyn Fn(&Target) -> bool| self.call.targets.iter().any(fits);
        let named = |kind, id: &str| any(&|target| target.kind == kind && target.id == id);
        let is_at = |target: &Target, path: &str| target.is_a_file() && target.id == path;
        match thing {
            _ if !thing.is_on_this_computer() => false,
            Same(thing) => any(&|target| target.is(thing)),
            File(file) => self.origin(file).is_some(),
            Named(kind, id) => named(*kind, id),
            Any(kind) => any(&|target| target.kind == *kind),
            Path(path) => any(&|target| is_at(target, path)),
            Opened(path) => any(&|target| is_at(target, path) && target.opens()),
            New(path) => {
                let is_its_folder = |target: &Target| {
                    target.kind == TargetKind::Folder
                        && target.id.trim_end_matches(['/', '\\']) == folder_of(path)
                };
                named(TargetKind::File, path) || any(&is_its_folder)
            }
            Renamed(file, name) => match self.origin(file) {
                Some(Some(target)) => target
                    .new_name()
                    .is_some_and(|new| new == *name || is_moment_name(name, &file.path)),
                Some(None) => any(&|target| is_at(target, &renamed(&file.path, name))),
                None => false,
            },
            Along(_) => true,
            Unknown => false,
        }
    }
}

impl Thing<'_> {
    /// True for what has no path.
    fn is_on_this_computer(&self) -> bool {
        match self {
            File(file) => is_local_path(&file.path),
            Path(path) | Opened(path) | New(path) | Along(path) => is_local_path(path),
            Renamed(file, name) => {
                let is_plain = !name.is_empty() && !name.contains(['/', '\\']);
                is_plain && is_local_path(&file.path) && is_local_path(&renamed(&file.path, name))
            }
            Same(_) | Named(..) | Any(_) | Unknown => true,
        }
    }
}

/// Without the slash at its end.
fn folder_of(path: &str) -> &str {
    path.rsplit_once(['/', '\\'])
        .map_or("", |(folder, _)| folder)
}

/// The path of a file after it got this name in the same folder.
fn renamed(path: &str, name: &str) -> String {
    let folder = path.len() - path.rsplit(['/', '\\']).next().unwrap_or(path).len();
    format!("{}{name}", &path[..folder])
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
            Need::ReadsAt(source, paths) => {
                self.may_read(*source) && paths.iter().all(|path| is_local_path(path))
            }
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
            Need::AsksAboutNoLink | Need::Launcher => false,
        }
    }

    fn refusal(&self, need: &Need) -> String {
        let what = match need {
            Need::Reads(source) | Need::ReadsAt(source, _) | Need::Interrupts(source)
                if !self.may_read(*source) =>
            {
                let why = match self.declares(*source) {
                    true => ", which its call does not say",
                    false => "",
                };
                return format!("{} may not read {source:?}{why}", self.spec.id);
            }
            Need::Nothing | Need::Reads(_) => "do this".to_owned(),
            Need::ReadsAt(..) => ELSEWHERE.to_owned(),
            Need::AsksAboutNoLink => "ask about a link that nobody may open".to_owned(),
            Need::Interrupts(source) => format!("interrupt the person to read {source:?}"),
            Need::Copies => "copy in another app".to_owned(),
            Need::Shows => "show anything".to_owned(),
            Need::Keeps => "add this to what is saved".to_owned(),
            Need::Acts(risk, things) => self.missing(*risk, things).to_owned(),
            Need::Launcher => "do what is left to the launcher".to_owned(),
        };
        let step = match self.running {
            None => " in prepare",
            Some(_) if self.open().is_none() => " before recheck",
            Some(_) => "",
        };
        format!("{} may not {what}{step}", self.spec.id)
    }

    /// The first thing that stands in the way.
    fn missing(&self, risk: Risk, things: &[Thing]) -> &'static str {
        let mut missing = things.iter().filter(|thing| match self.open() {
            Some(running) => !running.names(thing),
            None => !thing.is_on_this_computer(),
        });
        match missing.next() {
            Some(thing) if !thing.is_on_this_computer() => ELSEWHERE,
            Some(Opened(path)) if self.names(&Path(path)) => {
                "open a file, because its call does not say that it opens it"
            }
            Some(Renamed(file, _)) if self.names(&File(file)) => {
                "give a file a name that its call does not say"
            }
            _ if risk == Risk::Destroy => "destroy what its call does not name",
            _ => "change what its call does not name",
        }
    }

    fn names(&self, thing: &Thing) -> bool {
        self.open().is_some_and(|running| running.names(thing))
    }

    pub(super) fn front(&self) -> Answer<&Front> {
        let need = Need::Reads(ReadSource::Apps);
        if self.allows(&need) {
            Ok(&self.front)
        } else {
            Refuse::refuse(self.refusal(&need))
        }
    }

    pub(super) fn waited(&self) -> Duration {
        let all = self.waited.lock().unwrap_or_else(PoisonError::into_inner);
        let running = match all.now {
            0 => Duration::ZERO,
            _ => self.services.clock().elapsed().saturating_sub(all.since),
        };
        all.over + running
    }

    /// Does not count the time until the answer as time that the work takes, if
    /// the method `waits` for somebody.
    fn takes_its_time<'a, T: Send + 'a>(
        &'a self,
        answer: Later<'a, T>,
        waits: bool,
    ) -> Later<'a, T> {
        if !waits {
            return answer;
        }
        Box::pin(async move {
            let _wait = Wait::start(&self.waited, self.services.clock());
            answer.await
        })
    }

    /// The same if the system may first ask the person for this permission. Nothing
    /// tells when its question is open, so until the system says that it will not
    /// ask, all the time of the method counts as waiting.
    fn may_ask_for<'a, T: Send + 'a>(
        &'a self,
        answer: Later<'a, T>,
        permission: Permission,
    ) -> Later<'a, T> {
        Box::pin(async move {
            let permissions = self.services.platform().permissions();
            let will_not_ask = matches!(
                permissions.state(permission, None).await,
                Ok(PermissionState::Allowed | PermissionState::Denied)
                    | Err(CapabilityError::Unsupported(_))
            );
            self.takes_its_time(answer, !will_not_ask).await
        })
    }

    /// Lets the running call go on with a file that it just made, or that it
    /// changed and that was `before`.
    fn goes_on_with<'a, T>(
        &'a self,
        answer: Later<'a, T>,
        before: Option<&'a FileInfo>,
    ) -> Later<'a, T>
    where
        T: Clone + Into<Option<FileInfo>> + Send + 'a,
    {
        Box::pin(async move {
            let file = answer.await?;
            if let (Some(running), Some(file)) = (&self.running, file.clone().into()) {
                let from = before.and_then(|before| running.origin(before)).flatten();
                let now = file.target();
                let mut made = running.made.lock().unwrap_or_else(PoisonError::into_inner);
                made.push(Made { now, from });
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
/// `Unsupported` to every action. The names at the end of a line are methods of
/// the guard that the answer goes through in this order, with what else each
/// gets.
macro_rules! guard {
    ($($trait:ident $part:ident {
        $($method:ident($($name:ident: $type:ty),*) -> $answer:ty = $need:expr $(, $then:ident($given:expr))*;)*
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
                $(let answer = self.$then(answer, $given);)*
                answer
            }
        )*})*
    };
}

guard! {
    Appearance appearance {
        look() -> Answer<Look> = Need::Nothing;
        watch(on_change: Box<dyn Fn(Look) + Send + Sync>) -> Answer<()> = Need::Launcher;
        themes() -> Later<'a, Themes> = Need::Nothing, may_ask_for(Permission::AutomationSystemEvents);
        set_themes(themes: Themes) -> Later<'a, ()> = Need::changes([Named(TargetKind::Setting, Themes::ID.to_owned())]), may_ask_for(Permission::AutomationSystemEvents);
    }
    Apps apps {
        installed() -> Later<'a, Vec<AppInfo>> = Need::Reads(ReadSource::Apps);
        running() -> Later<'a, Vec<RunningApp>> = Need::Reads(ReadSource::Apps);
        launch(id: &'a AppId) -> Later<'a, ()> = Need::changes([app(id)]);
        open(what: &'a OpenTarget, with: Option<&'a AppId>) -> Later<'a, ()> = Need::opens(what, with);
        usual_for(what: &'a OpenTarget) -> Later<'a, Option<AppInfo>> = Need::asks_about(ReadSource::Apps, what);
        that_open(what: &'a OpenTarget) -> Later<'a, Vec<AppInfo>> = Need::asks_about(ReadSource::Apps, what);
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
        read(may_ask: MayAsk) -> Later<'a, Copied> = Need::reads(ReadSource::Clipboard, may_ask), takes_its_time(may_ask == MayAsk::Yes);
        write(contents: ClipboardContents, privacy: CopyPrivacy) -> Later<'a, u64> = Need::puts_on_the_clipboard(&contents);
    }
    Computer computer {
        details() -> Later<'a, ComputerDetails> = Need::Reads(ReadSource::Computer);
    }
    Drives drives {
        external() -> Later<'a, Vec<Drive>> = Need::Reads(ReadSource::Computer);
        eject(drive: &'a Drive) -> Later<'a, ()> = Need::changes([Same(drive.target())]);
    }
    FileManager file_manager {
        front_folder(front: &'a Front, may_ask: MayAsk) -> Later<'a, FrontFolder> = Need::reads(ReadSource::FileNames, may_ask), takes_its_time(may_ask == MayAsk::Yes);
        desktop() -> Later<'a, String> = Need::Reads(ReadSource::FileNames);
        selected_files(front: &'a Front, may_ask: MayAsk) -> Later<'a, Vec<String>> = Need::reads(ReadSource::FileNames, may_ask), takes_its_time(may_ask == MayAsk::Yes);
        reveal(path: &'a str) -> Later<'a, ()> = Need::changes([Path(path)]);
        restart() -> Later<'a, ()> = Need::destroys([Any(TargetKind::App)]);
    }
    Files files {
        info(path: &'a str) -> Later<'a, Option<FileInfo>> = Need::ReadsAt(ReadSource::FileNames, vec![path]), may_ask_for(Permission::FilesAndFolders);
        list(folder: &'a str) -> Later<'a, Vec<FileInfo>> = Need::ReadsAt(ReadSource::FileNames, vec![folder]), may_ask_for(Permission::FilesAndFolders);
        read(file: &'a FileInfo, start: u64, longest: u32) -> Later<'a, Vec<u8>> = Need::ReadsAt(ReadSource::Files, vec![&file.path]), may_ask_for(Permission::FilesAndFolders);
        create(path: &'a str, contents: &'a [u8]) -> Later<'a, FileInfo> = Need::changes([New(path)]), goes_on_with(None), may_ask_for(Permission::FilesAndFolders);
        append(file: &'a FileInfo, contents: &'a [u8]) -> Later<'a, FileInfo> = Need::changes([File(file)]), goes_on_with(Some(file)), may_ask_for(Permission::FilesAndFolders);
        cut_end(file: &'a FileInfo, ending: &'a [u8]) -> Later<'a, FileInfo> = Need::changes([File(file)]), goes_on_with(Some(file)), may_ask_for(Permission::FilesAndFolders);
        rename(file: &'a FileInfo, name: &'a str) -> Later<'a, FileInfo> = Need::changes([Renamed(file, name)]), goes_on_with(Some(file)), may_ask_for(Permission::FilesAndFolders);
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
        sleep() -> Later<'a, SleepStart> = Need::changes([Any(TargetKind::Computer)]), takes_its_time(true);
        watch(on_event: Box<dyn Fn(PowerEvent) + Send + Sync>) -> Answer<()> = Need::Launcher;
        end_session(how: SessionEnd) -> Later<'a, ()> = Need::destroys([Any(TargetKind::Computer)]), may_ask_for(Permission::AutomationLoginWindow);
    }
    Processes processes {
        info(id: u32) -> Later<'a, Option<ProcessInfo>> = Need::Reads(ReadSource::Processes);
        load() -> Later<'a, Vec<ProcessLoad>> = Need::Reads(ReadSource::Processes);
        stop(process: &'a ProcessInfo, how: StopHow) -> Later<'a, CloseResult> = Need::destroys([Same(process.target())]);
    }
    Region region {
        details() -> Answer<RegionDetails> = Need::Nothing;
    }
    ScreenCapture screen_capture {
        all_screens() -> Later<'a, Vec<(Screen, Bitmap)>> = Need::Reads(ReadSource::Screen);
        pick_area() -> Later<'a, Picked<(Rect, Bitmap)>> = Need::Interrupts(ReadSource::Screen), takes_its_time(true);
        pick_color() -> Later<'a, Picked<PickedColor>> = Need::Interrupts(ReadSource::Screen), takes_its_time(true);
    }
    SecretStore secrets {
        get(name: &'a SecretName) -> Later<'a, Option<Secret>> = Need::Launcher;
        set(name: &'a SecretName, secret: Secret) -> Later<'a, ()> = Need::Launcher;
        delete(name: &'a SecretName) -> Later<'a, ()> = Need::Launcher;
    }
    Selection selection {
        text(from: &'a Front, may_ask: MayAsk) -> Later<'a, Selected> = Need::reads(ReadSource::Selection, may_ask), takes_its_time(may_ask == MayAsk::Yes);
        text_by_copying(from: &'a Front, may_ask: MayAsk) -> Later<'a, CopiedSelection> = Need::copies(may_ask), takes_its_time(may_ask == MayAsk::Yes);
    }
    Sounds sounds {
        play(samples: Vec<f32>) -> Later<'a, ()> = Need::Shows;
    }
    Speech speech {
        voices() -> Later<'a, Vec<Voice>> = Need::Nothing;
        speak(request: SpeechRequest) -> Later<'a, ()> = Need::Shows, takes_its_time(true);
        set_paused(paused: bool) -> Later<'a, ()> = Need::Shows;
        stop() -> Later<'a, ()> = Need::Shows;
    }
    SystemIndex system_index {
        search(query: IndexQuery, cancel: Cancellation) -> Later<'a, IndexHits> = Need::searches(&query);
    }
    TextRecognition text_recognition {
        recognize(image: &'a Bitmap) -> Later<'a, RecognizedText> = Need::Nothing;
    }
    Trash trash {
        summary() -> Later<'a, TrashSummary> = Need::Reads(ReadSource::FileNames), may_ask_for(Permission::AutomationFinder);
        empty() -> Later<'a, ()> = Need::destroys([Any(TargetKind::Trash)]), may_ask_for(Permission::AutomationFinder);
        put(file: &'a FileInfo) -> Later<'a, Option<FileInfo>> = Need::changes([File(file)]), goes_on_with(Some(file)), may_ask_for(Permission::FilesAndFolders);
        put_back(file: &'a FileInfo, to: &'a str) -> Later<'a, FileInfo> = Need::changes([File(file), Path(to)]), goes_on_with(Some(file)), may_ask_for(Permission::FilesAndFolders);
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
        let id = Record::target_id(change.collection, &change.id);
        record.push(match change.expected {
            Some(version) => Same(Target::new(TargetKind::Record, id, "").fact("version", version)),
            None => Named(TargetKind::Record, id),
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
