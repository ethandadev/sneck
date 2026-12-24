use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Later, ProcessInfo, unsupported_later};
use crate::action::{Target, TargetKind};
use crate::names::AppId;
use crate::value::Timestamp;

/// An app that can be opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct AppInfo {
    pub id: AppId,
    pub name: String,
    /// Windows apps from the store have none that another program can use.
    pub path: Option<String>,
}

impl AppInfo {
    /// For opening it, or for opening something with it.
    pub fn target(&self) -> Target {
        Target::new(TargetKind::App, self.id.as_str(), &self.name)
    }
}

/// An app that is open. Process ids are used again, so only the id together
/// with the start time means one app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunningApp {
    pub app: AppInfo,
    pub process: u32,
    pub started_at: Timestamp,
    /// It runs as administrator, so Windows keeps Sneck from typing into it.
    pub elevated: bool,
}

impl RunningApp {
    pub fn target(&self) -> Target {
        // The same app can be open twice.
        let id = format!("{}#{}", self.app.id, self.process);
        Target::new(TargetKind::App, id, &self.app.name).fact("started_at", self.started_at)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    /// The call has it as a target of kind `link`, with exactly these characters
    /// as its id, and its entry or `sends` says where it leads. See `LinkKind`.
    Link(String),
    /// The full path of a file or folder that the call has as a target with
    /// `Target::opened`. An operation that makes a file and then opens it names
    /// the new path too.
    Path(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseResult {
    Closed,
    /// It still runs after a few seconds, often because it asks to save.
    StillOpen,
    /// Its windows are gone, but it goes on without one.
    InBackground,
}

pub trait Apps: Send + Sync {
    fn installed(&self) -> Later<'_, Vec<AppInfo>> {
        unsupported_later()
    }

    /// Apps with a window or a Dock icon, not every process.
    fn running(&self) -> Later<'_, Vec<RunningApp>> {
        unsupported_later()
    }

    /// Opens the app, or brings it to the front if it is open. The call has it as
    /// `AppInfo::target`.
    fn launch<'a>(&'a self, _app: &'a AppId) -> Later<'a, ()> {
        unsupported_later()
    }

    /// Opens something, with the usual app if none is named. The call has a named
    /// one as `AppInfo::target`.
    fn open<'a>(&'a self, _what: &'a OpenTarget, _with: Option<&'a AppId>) -> Later<'a, ()> {
        unsupported_later()
    }

    /// The app that `open` uses if none is named, or nothing if this computer has
    /// none for it.
    fn usual_for<'a>(&'a self, _what: &'a OpenTarget) -> Later<'a, Option<AppInfo>> {
        unsupported_later()
    }

    /// The apps that this computer names for opening it, in the order it gives,
    /// or none. Any other app can still be named to `open`.
    fn that_open<'a>(&'a self, _what: &'a OpenTarget) -> Later<'a, Vec<AppInfo>> {
        unsupported_later()
    }

    /// Asks it to close, so that it can still ask to save.
    fn quit<'a>(&'a self, _app: &'a RunningApp) -> Later<'a, CloseResult> {
        unsupported_later()
    }

    /// Every process that belongs to it, with its own. Say how many there are,
    /// and make no fact of it, because a browser starts and ends them all the
    /// time.
    fn processes<'a>(&'a self, _app: &'a RunningApp) -> Later<'a, Vec<ProcessInfo>> {
        unsupported_later()
    }

    /// Ends it at once, with all its processes. Unsaved work is lost.
    fn force_quit<'a>(&'a self, _app: &'a RunningApp) -> Later<'a, CloseResult> {
        unsupported_later()
    }

    /// The app's own icon as a PNG of at least this many pixels.
    fn icon<'a>(&'a self, _app: &'a AppId, _pixels: u32) -> Later<'a, Vec<u8>> {
        unsupported_later()
    }
}
