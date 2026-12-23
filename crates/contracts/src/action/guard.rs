use super::handler::{ScreenSink, Services};
use super::{OperationSpec, ReadSource, ResolvedCall, Risk, TargetKind};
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
    Themes, Trash, TrashSummary, Voice, WindowInfo, Windows, is_local_path,
};
use crate::clock::Clock;
use crate::names::{AppId, DeviceName, RecordId};
use crate::outbound::{Outbound, OutboundRequest, OutboundResponse};
use crate::problem::Problem;
use crate::random::{Chance, SecureRandom};
use crate::storage::{Collection, Record, RecordChange, Records, StoreError, Stored};
use crate::system::{Permission, System};
use crate::task::{BoxFuture, Cancellation};

/// Everything an operation can reach, held to its entry in the catalog and to
/// the call that may run. The person decides by these two, so code that does
/// more than they say gets `Blocked` and never a silent yes.
pub(super) struct Guard<'a> {
    pub services: &'a dyn Services,
    pub spec: &'a OperationSpec,
    /// The call that runs. Nothing in `prepare`, where nothing may change and
    /// nothing may be sent.
    pub running: Option<ResolvedCall>,
}

/// What a method does.
#[derive(Clone, Copy)]
enum Need<'a> {
    /// Answers with nothing private and changes nothing.
    Nothing,
    /// The entry has to name this source, unless there is none.
    Reads(ReadSource),
    /// Shows or plays something, which risk `read` may do too, but not before
    /// `execute`.
    Shows,
    Changes,
    /// Changes too, and the call has to name this link and say where it leads.
    OpensLink(&'a str),
    /// Changes too, and the call has to name this file or folder.
    OpensPath(&'a str),
    Destroys,
    /// Belongs to the launcher itself. No operation has a use for it.
    Launcher,
}

impl<'a> Need<'a> {
    fn opens(what: &'a OpenTarget) -> Self {
        match what {
            OpenTarget::Link(link) => Self::OpensLink(link),
            OpenTarget::Path(path) => Self::OpensPath(path),
        }
    }
}

impl Guard<'_> {
    fn allows(&self, need: Need) -> bool {
        // Whichever of the two promises less.
        let call = self.running.as_ref();
        let risk = call.map(|call| call.risk.min(self.spec.risk));
        match need {
            Need::Nothing => true,
            Need::Reads(source) => {
                let reads = &self.spec.reads;
                // Whoever may look inside files may also know their names.
                let inside = source == ReadSource::FileNames && reads.contains(&ReadSource::Files);
                inside || reads.contains(&source)
            }
            Need::Shows => risk.is_some(),
            Need::Changes => risk >= Some(Risk::Change),
            Need::OpensLink(link) => {
                risk >= Some(Risk::Change)
                    && call.is_some_and(|call| {
                        call.names(&[TargetKind::Link], link) && self.spec.says_where(link, call)
                    })
            }
            Need::OpensPath(path) => {
                risk >= Some(Risk::Change)
                    && is_local_path(path)
                    && call.is_some_and(|call| {
                        call.names(&[TargetKind::File, TargetKind::Folder], path)
                    })
            }
            Need::Destroys => risk == Some(Risk::Destroy),
            Need::Launcher => false,
        }
    }

    fn refusal(&self, need: Need) -> String {
        let what = match need {
            Need::Nothing => "do this".to_owned(),
            Need::Reads(source) => format!("read {source:?}"),
            Need::Shows => "show anything".to_owned(),
            Need::Changes => "change anything".to_owned(),
            Need::OpensLink(_) | Need::OpensPath(_) => {
                "open what its call does not name".to_owned()
            }
            Need::Destroys => "destroy anything".to_owned(),
            Need::Launcher => "do what is left to the launcher".to_owned(),
        };
        let step = match self.running {
            None => " in prepare",
            Some(_) => "",
        };
        format!("{} may not {what}{step}", self.spec.id)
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
/// `Unsupported` to every action.
macro_rules! guard {
    ($($trait:ident $part:ident {
        $($method:ident($($name:ident: $type:ty),*) -> $answer:ty = $need:expr;)*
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
                if self.allows(need) {
                    self.services.platform().$part().$method($($name),*)
                } else {
                    Refuse::refuse(self.refusal(need))
                }
            }
        )*})*
    };
}

guard! {
    Appearance appearance {
        look() -> Answer<Look> = Need::Nothing;
        watch(on_change: Box<dyn Fn(Look) + Send + Sync>) -> Answer<()> = Need::Launcher;
        themes() -> Later<'a, Themes> = Need::Nothing;
        set_themes(themes: Themes) -> Later<'a, ()> = Need::Changes;
    }
    Apps apps {
        installed() -> Later<'a, Vec<AppInfo>> = Need::Reads(ReadSource::Apps);
        running() -> Later<'a, Vec<RunningApp>> = Need::Reads(ReadSource::Apps);
        launch(app: &'a AppId) -> Later<'a, ()> = Need::Changes;
        open(what: &'a OpenTarget, with: Option<&'a AppId>) -> Later<'a, ()> = Need::opens(what);
        quit(app: &'a RunningApp) -> Later<'a, CloseResult> = Need::Changes;
        processes(app: &'a RunningApp) -> Later<'a, Vec<ProcessInfo>> = Need::Reads(ReadSource::Apps);
        force_quit(app: &'a RunningApp) -> Later<'a, CloseResult> = Need::Destroys;
        icon(app: &'a AppId, pixels: u32) -> Later<'a, Vec<u8>> = Need::Nothing;
    }
    AudioOutput audio_output {
        current() -> Later<'a, SoundDevice> = Need::Nothing;
        set_volume(device: &'a DeviceName, volume: u8) -> Later<'a, SoundDevice> = Need::Changes;
        set_muted(device: &'a DeviceName, muted: bool) -> Later<'a, SoundDevice> = Need::Changes;
    }
    Clipboard clipboard {
        change() -> Answer<u64> = Need::Nothing;
        read(may_ask: MayAsk) -> Later<'a, Copied> = Need::Reads(ReadSource::Clipboard);
        write(contents: ClipboardContents, privacy: CopyPrivacy) -> Later<'a, u64> = Need::Changes;
    }
    Computer computer {
        details() -> Later<'a, ComputerDetails> = Need::Reads(ReadSource::Computer);
    }
    Drives drives {
        external() -> Later<'a, Vec<Drive>> = Need::Nothing;
        eject(drive: &'a Drive) -> Later<'a, ()> = Need::Changes;
    }
    FileManager file_manager {
        front_folder(front: &'a Front, may_ask: MayAsk) -> Later<'a, FrontFolder> = Need::Reads(ReadSource::FileNames);
        selected_files(front: &'a Front, may_ask: MayAsk) -> Later<'a, Vec<String>> = Need::Reads(ReadSource::FileNames);
        reveal(path: &'a str) -> Later<'a, ()> = Need::OpensPath(path);
        restart() -> Later<'a, ()> = Need::Changes;
    }
    Files files {
        info(path: &'a str) -> Later<'a, Option<FileInfo>> = Need::Reads(ReadSource::FileNames);
        list(folder: &'a str) -> Later<'a, Vec<FileInfo>> = Need::Reads(ReadSource::FileNames);
        read(file: &'a FileInfo, start: u64, longest: u32) -> Later<'a, Vec<u8>> = Need::Reads(ReadSource::Files);
        create(path: &'a str, contents: &'a [u8]) -> Later<'a, FileInfo> = Need::Changes;
        append(file: &'a FileInfo, contents: &'a [u8]) -> Later<'a, FileInfo> = Need::Changes;
        cut_end(file: &'a FileInfo, ending: &'a [u8]) -> Later<'a, FileInfo> = Need::Changes;
        rename(file: &'a FileInfo, name: &'a str) -> Later<'a, FileInfo> = Need::Changes;
    }
    Hotkeys hotkeys {
        register(keys: &'a KeyCombo, on_press: OnPress) -> Later<'a, HotkeyId> = Need::Launcher;
        unregister(id: HotkeyId) -> Later<'a, ()> = Need::Launcher;
    }
    Lock lock {
        lock() -> Later<'a, ()> = Need::Changes;
        state() -> Later<'a, LockState> = Need::Nothing;
    }
    LoginItem login_item {
        state() -> Later<'a, LoginItemState> = Need::Nothing;
        set(on: bool) -> Later<'a, LoginItemState> = Need::Launcher;
    }
    Microphone microphone {
        defaults() -> Later<'a, Vec<SoundDevice>> = Need::Nothing;
        set_volume(device: &'a DeviceName, volume: u8) -> Later<'a, SoundDevice> = Need::Changes;
        set_muted(device: &'a DeviceName, muted: bool) -> Later<'a, SoundDevice> = Need::Changes;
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
        paste(into: &'a Front, clipboard: u64) -> Later<'a, PasteResult> = Need::Changes;
    }
    Permissions permissions {
        state(permission: Permission, app: Option<&'a AppInfo>) -> Later<'a, PermissionState> = Need::Nothing;
        ask(permission: Permission, app: Option<&'a AppInfo>) -> Later<'a, ()> = Need::Launcher;
    }
    Ports ports {
        users(port: u16) -> Later<'a, Vec<PortUse>> = Need::Reads(ReadSource::Processes);
    }
    Power power {
        stay_awake(request: AwakeRequest) -> Later<'a, ()> = Need::Changes;
        allow_sleep() -> Later<'a, ()> = Need::Changes;
        can_sleep() -> Later<'a, bool> = Need::Nothing;
        sleep() -> Later<'a, SleepStart> = Need::Changes;
        watch(on_event: Box<dyn Fn(PowerEvent) + Send + Sync>) -> Answer<()> = Need::Launcher;
        end_session(how: SessionEnd) -> Later<'a, ()> = Need::Destroys;
    }
    Processes processes {
        info(id: u32) -> Later<'a, Option<ProcessInfo>> = Need::Reads(ReadSource::Processes);
        load() -> Later<'a, Vec<ProcessLoad>> = Need::Reads(ReadSource::Processes);
        stop(process: &'a ProcessInfo, how: StopHow) -> Later<'a, CloseResult> = Need::Destroys;
    }
    ScreenCapture screen_capture {
        all_screens() -> Later<'a, Vec<(Screen, Bitmap)>> = Need::Reads(ReadSource::Screen);
        pick_area() -> Later<'a, Picked<(Rect, Bitmap)>> = Need::Reads(ReadSource::Screen);
        pick_color() -> Later<'a, Picked<PickedColor>> = Need::Reads(ReadSource::Screen);
    }
    SecretStore secrets {
        get(name: &'a SecretName) -> Later<'a, Option<Secret>> = Need::Launcher;
        set(name: &'a SecretName, secret: Secret) -> Later<'a, ()> = Need::Launcher;
        delete(name: &'a SecretName) -> Later<'a, ()> = Need::Launcher;
    }
    Selection selection {
        text(from: &'a Front, may_ask: MayAsk) -> Later<'a, Selected> = Need::Reads(ReadSource::Selection);
        text_by_copying(from: &'a Front, may_ask: MayAsk) -> Later<'a, CopiedSelection> = Need::Reads(ReadSource::Selection);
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
        empty() -> Later<'a, ()> = Need::Destroys;
        put(file: &'a FileInfo) -> Later<'a, Option<FileInfo>> = Need::Changes;
        put_back(file: &'a FileInfo, to: &'a str) -> Later<'a, FileInfo> = Need::Changes;
    }
    Windows windows {
        front() -> Later<'a, Front> = Need::Reads(ReadSource::Apps);
        list() -> Later<'a, Vec<WindowInfo>> = Need::Reads(ReadSource::Apps);
        focus(window: &'a WindowInfo) -> Later<'a, ()> = Need::Changes;
        place(window: &'a WindowInfo, frame: Rect) -> Later<'a, Rect> = Need::Changes;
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

    fn screen(&self) -> &dyn ScreenSink {
        match self.running {
            None => &Missing,
            Some(_) => self.services.screen(),
        }
    }
}

impl Outbound for Guard<'_> {
    fn send(&self, request: OutboundRequest) -> BoxFuture<'_, Result<OutboundResponse, Problem>> {
        let to = request.host.clone().into();
        let mut allowed = self.running.iter().flat_map(|call| &call.sends);
        if allowed.any(|outgoing| outgoing.to == to) {
            self.services.outbound().send(request)
        } else {
            let message = format!("{} may not send anything to {to}", self.spec.id);
            Box::pin(std::future::ready(Err(
                CapabilityError::Blocked(message).into()
            )))
        }
    }
}

impl Guard<'_> {
    fn stored<'a, T: Send + 'a>(
        &'a self,
        need: Need,
        answer: impl FnOnce(&'a dyn Records) -> Stored<'a, T>,
    ) -> Stored<'a, T> {
        if self.allows(need) {
            answer(self.services.records())
        } else {
            let message = self.refusal(need);
            Box::pin(std::future::ready(Err(StoreError::Failed { message })))
        }
    }
}

fn to_read(collection: Collection) -> Need<'static> {
    match collection {
        Collection::Rates => Need::Nothing,
        Collection::Clipboard => Need::Reads(ReadSource::ClipboardHistory),
        _ => Need::Reads(ReadSource::Saved),
    }
}

/// What an operation of risk `read` may keep for the next time.
fn to_write(collection: Collection) -> Need<'static> {
    match collection {
        Collection::Rates | Collection::SearchHistory | Collection::WeatherPlaces => Need::Shows,
        _ => Need::Changes,
    }
}

impl Records for Guard<'_> {
    fn get<'a>(&'a self, collection: Collection, id: &'a RecordId) -> Stored<'a, Option<Record>> {
        self.stored(to_read(collection), |records| records.get(collection, id))
    }

    fn list(&self, collection: Collection) -> Stored<'_, Vec<Record>> {
        self.stored(to_read(collection), |records| records.list(collection))
    }

    fn change(&self, changes: Vec<RecordChange>) -> Stored<'_, Vec<u64>> {
        let need = changes
            .iter()
            .map(|change| to_write(change.collection))
            .find(|need| !self.allows(*need))
            .unwrap_or(Need::Nothing);
        self.stored(need, |records| records.change(changes))
    }
}
