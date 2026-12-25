use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::operation::Started;
use crate::action::Reach;
use crate::message::{Message, Method, Party, Request};
use crate::names::{FieldName, HandlerId, ViewId};
use crate::view::{Kept, NodeId, Toast, ViewEvent, ViewOwner, ViewUpdate};

pub const METHODS: &[Method] = &[
    Method::notice::<ViewOpened>(),
    Method::notice::<ViewChanged>(),
    Method::notice::<ViewClosed>(),
    Method::notice::<ToastChanged>(),
    Method::notice::<ToastClosed>(),
    Method::request::<ViewUsed>(),
    Method::notice::<LeaveView>(),
    Method::notice::<ViewLost>(),
    Method::notice::<OpenViewLink>(),
    Method::request::<RestartView>(),
    Method::request::<PickFiles>(),
];

/// A new view, still empty, or one that was there before the launcher was
/// hidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ViewOpened {
    pub view: ViewId,
    pub title: String,
    pub owner: ViewOwner,
    /// What the person had left in it.
    pub kept: Option<Kept>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ViewChanged {
    pub update: ViewUpdate,
    /// What the handlers in this update do. They add to those of earlier
    /// updates, because an id never changes its meaning. Empty for an extension,
    /// whose handlers all are `unseen`.
    pub effects: BTreeMap<HandlerId, Effect>,
}

/// What a button or a key in a view of our own does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Effect {
    /// The length of the bar on it.
    pub reach: Reach,
    /// As a sentence. `Screen::on` gets it from the action.
    pub does: String,
    /// The fields whose content it sends away.
    pub leaves: Vec<FieldName>,
}

/// The owner ended. Everything about the view can go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ViewClosed {
    pub view: ViewId,
}

/// Shows, replaces or takes away the toast of a command. It can come after
/// `view.closed`, and its buttons still answer with `view.used`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ToastChanged {
    pub view: ViewId,
    /// The one from the extension. Once the person has closed a toast, nothing
    /// that comes with its number shows it again.
    pub number: u32,
    pub toast: Option<Toast>,
}

/// The person closed a toast. Not sent when the extension took it away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ToastClosed {
    pub view: ViewId,
    pub number: u32,
}

/// The person did something in a view. For a view of our own the reply says how
/// it went. For an extension it is always `done` without anything more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ViewUsed {
    pub event: ViewEvent,
}

/// Esc in a view. It goes one page back, or closes if there is none under it.
/// Where `View::is_on_top` says no, nothing happens, because the page that the
/// person wanted to leave is gone already.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct LeaveView {
    /// The root of the page that the window showed when the person pressed Esc,
    /// or nothing if it had none to show.
    pub page: Option<NodeId>,
    pub kept: Kept,
}

/// The window missed an update or cannot draw one. The launcher ends the owner
/// and answers with `view.closed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ViewLost {
    pub view: ViewId,
}

/// The person pressed a link in a text. Nothing in a view leads anywhere by
/// itself. Every link is drawn as leaving, with its full address. The launcher
/// opens only what `LinkKind::of` knows as `web` or `mail`, because the text can
/// come from anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OpenViewLink {
    pub view: ViewId,
    pub url: String,
}

/// Starts what drew this view once more, in the same way as the first time, such
/// as from a hotkey. It is for a view that failed, and the launcher refuses it
/// for any other. The old view closes, and the reply names the new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RestartView {
    pub view: ViewId,
}

/// Opens the file dialog of the system for a `file-picker`. The launcher looks
/// the field up with `View::file_picker` and refuses the request if it is not
/// there. The dialog follows what the field says about files, folders, several
/// at once and hidden files. The launcher keeps the window open behind it, and
/// shows one dialog at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PickFiles {
    pub view: ViewId,
    pub field: NodeId,
    /// For a field that takes both files and folders on Windows, where a dialog
    /// offers only one of them. The window then has a button for each. A Mac
    /// offers both at once and ignores this.
    pub folders: bool,
}

/// Goes to the window that asked and to nobody else. The window puts the paths
/// into the field as if the person had typed them, so the owner of the view
/// hears of them like of every other value. If the view or the field has gone in
/// the meantime, it drops them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct PickedFiles {
    /// Full paths, in place of what the field held. Nothing if the person
    /// canceled, and then the field stays as it was.
    pub paths: Option<Vec<String>>,
}

impl Message for ViewOpened {
    const METHOD: &'static str = "view.opened";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ViewChanged {
    const METHOD: &'static str = "view.changed";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ViewClosed {
    const METHOD: &'static str = "view.closed";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ToastChanged {
    const METHOD: &'static str = "view.toast";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ToastClosed {
    const METHOD: &'static str = "view.toast-closed";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Message for ViewUsed {
    const METHOD: &'static str = "view.used";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Request for ViewUsed {
    type Reply = Started;
}

impl Message for LeaveView {
    const METHOD: &'static str = "view.leave";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Message for ViewLost {
    const METHOD: &'static str = "view.lost";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Message for OpenViewLink {
    const METHOD: &'static str = "view.open-link";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Message for RestartView {
    const METHOD: &'static str = "view.restart";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Request for RestartView {
    type Reply = Started;
}

impl Message for PickFiles {
    const METHOD: &'static str = "view.pick-files";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Request for PickFiles {
    type Reply = PickedFiles;
}
