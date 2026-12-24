use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::window::Happened;
use crate::capability::AppInfo;
use crate::message::{Message, Method, Party, Request};
use crate::names::AppId;

pub const METHODS: &[Method] = &[
    Method::request::<ListApps>(),
    Method::request::<FrontApp>(),
    Method::request::<OpenThing>(),
    Method::request::<FindUsualApp>(),
];

const EXTENSION: &[Party] = &[Party::Extension];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ListApps {
    /// Only apps that can open this file, folder or link.
    pub that_open: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AppList {
    pub apps: Vec<AppInfo>,
}

/// The app that was in front before the launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FrontApp {}

/// Opens a file or a folder by its full path, or a link. The launcher refuses a
/// path that `is_local_path` refuses and a link that `LinkKind::of` refuses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct OpenThing {
    pub what: String,
    pub with: Option<AppId>,
}

/// Asks which app `apps.open` uses for this if none is named. It refuses the same
/// paths and links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FindUsualApp {
    pub what: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct UsualApp {
    /// Nothing if this computer has none for it.
    pub app: Option<AppInfo>,
}

impl Message for ListApps {
    const METHOD: &'static str = "apps.list";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ListApps {
    type Reply = AppList;
}

impl Message for FrontApp {
    const METHOD: &'static str = "apps.front";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for FrontApp {
    type Reply = AppInfo;
}

impl Message for OpenThing {
    const METHOD: &'static str = "apps.open";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for OpenThing {
    type Reply = Happened;
}

impl Message for FindUsualApp {
    const METHOD: &'static str = "apps.usual";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for FindUsualApp {
    type Reply = UsualApp;
}
