use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Answer, Later, unsupported, unsupported_later};
use crate::action::{Target, TargetKind};

/// How the system looks right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Look {
    pub theme: Theme,
    /// The theme follows a schedule, so it can switch back by itself.
    pub scheduled: bool,
    pub reduced_motion: bool,
    pub more_contrast: bool,
    /// Times are written as `15:30` and not as `3:30 PM`.
    pub clock_24: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    Light,
    Dark,
}

/// The two switches of Windows, which can differ. A Mac has one, which is in
/// both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Themes {
    /// Nothing if it was never set, which looks light.
    pub apps: Option<Theme>,
    pub system: Option<Theme>,
}

impl Themes {
    pub(crate) const ID: &str = "themes";

    /// Both switches as they are before the change.
    pub fn target(&self) -> Target {
        let word = |theme| match theme {
            None => "not set",
            Some(Theme::Light) => "light",
            Some(Theme::Dark) => "dark",
        };
        Target::new(TargetKind::Setting, Self::ID, "Light or dark")
            .fact("apps", word(self.apps))
            .fact("system", word(self.system))
    }
}

pub trait Appearance: Send + Sync {
    fn look(&self) -> Answer<Look> {
        unsupported()
    }

    /// Calls back on every change, from any thread, for as long as the
    /// launcher runs.
    fn watch(&self, _on_change: Box<dyn Fn(Look) + Send + Sync>) -> Answer<()> {
        unsupported()
    }

    fn themes(&self) -> Later<'_, Themes> {
        unsupported_later()
    }

    /// Puts both switches as given, so that Undo can bring back what was there,
    /// also when that was nothing.
    fn set_themes(&self, _themes: Themes) -> Later<'_, ()> {
        unsupported_later()
    }
}
