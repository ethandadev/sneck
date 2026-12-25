use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Answer, Later, unsupported, unsupported_later};
use crate::action::{Target, TargetKind};
use crate::system::System;

/// How the system looks right now, and what the windows of Sneck do about it. A
/// window draws what stands here and never finds out by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Look {
    pub theme: Theme,
    /// The theme follows a schedule, so it can switch back by itself.
    pub scheduled: bool,
    pub reduced_motion: bool,
    pub more_contrast: bool,
    /// "Reduce transparency" on a Mac. On Windows, "Transparency effects" is off.
    pub less_transparency: bool,
    /// Times are written as `15:30` and not as `3:30 PM`.
    pub clock_24: bool,
    /// What the windows of Sneck are made of. A platform always answers `solid`,
    /// and `for_windows` decides.
    pub material: Material,
}

impl Look {
    /// The first macOS with glass.
    const FIRST_GLASS: u32 = 26;

    /// This look as a window gets it. `glass` is the setting `window.glass`. The
    /// launcher asks again whenever the look or that setting changes, and nothing
    /// else decides about glass.
    pub fn for_windows(self, system: System, version: (u32, u32), glass: bool) -> Self {
        let can = system == System::Macos && version.0 >= Self::FIRST_GLASS;
        let material = if can && glass && !self.less_transparency && !self.more_contrast {
            Material::Glass
        } else {
            Material::Solid
        };
        Self { material, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Material {
    Solid,
    /// The system draws its own glass behind the window, so the window leaves its
    /// ground empty.
    Glass,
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
