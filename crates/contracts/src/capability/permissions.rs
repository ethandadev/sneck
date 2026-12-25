use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{AppInfo, Later, unsupported_later};
use crate::system::Permission;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionState {
    Allowed,
    /// Allowed for some apps. Ask about one app to know more.
    SomeApps,
    Denied,
    /// The system would show its question.
    NotAsked,
    /// The system does not say.
    Unknown,
}

/// Whether the system may show its own permission question. Opening the
/// launcher must never cause one, and running an action may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MayAsk {
    Yes,
    No,
}

/// A newer macOS gives some permissions for each app that Sneck reads or
/// controls. `app` is that app, and nothing stands for all of them.
pub trait Permissions: Send + Sync {
    /// Never shows a question. macOS does not say whether Files & Folders is given,
    /// so there the answer for it is `Unknown`. The guard goes by this to know
    /// when a method may wait for the person.
    fn state<'a>(
        &'a self,
        _permission: Permission,
        _app: Option<&'a AppInfo>,
    ) -> Later<'a, PermissionState> {
        unsupported_later()
    }

    /// Shows the system's question, or opens its settings where the person can
    /// allow it. The answer comes later, through `state`.
    fn ask<'a>(&'a self, _permission: Permission, _app: Option<&'a AppInfo>) -> Later<'a, ()> {
        unsupported_later()
    }
}
