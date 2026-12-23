use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Later, unsupported_later};

/// Something drawn over the screen that clicks pass through and that never
/// takes the keyboard, for actions 97 and 98.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct OverlayRequest {
    /// Which of our own drawings, such as `parade`.
    pub drawing: String,
    /// The screen to use, from `Windows::screens`.
    pub screen: u32,
    /// Counts the time asleep too.
    pub length_ms: u32,
    pub motion: OverlayMotion,
    /// Something of this size that moves across the screen once. Without it the
    /// drawing covers the whole screen.
    pub crosses: Option<OverlaySize>,
    pub over_full_screen: OverFullScreen,
}

/// How it moves. Its place always comes from the clock, never from counting
/// frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum OverlayMotion {
    Smooth,
    /// Jumps now and then, for reduced motion.
    Steps {
        every_ms: u32,
    },
    /// A card that does not move, for reduced motion.
    Still,
}

/// In the units of the desktop. See `Rect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OverlaySize {
    pub width: u32,
    pub height: u32,
}

/// What happens while another app fills the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum OverFullScreen {
    /// It is drawn over that app, or refused with `Blocked` if that cannot be
    /// done.
    Covers,
    /// It is hidden until then. Its time goes on.
    Hides,
}

impl OverlayRequest {
    pub fn length(&self) -> Duration {
        Duration::from_millis(self.length_ms.into())
    }
}

pub trait Overlays: Send + Sync {
    /// Shows it. The same drawing again starts over and never makes a second
    /// window. It closes by itself after its time, even if drawing failed. If
    /// its screen goes away, it goes on at the same point on one that is left.
    fn show(&self, _overlay: OverlayRequest) -> Later<'_, ()> {
        unsupported_later()
    }

    fn close<'a>(&'a self, _drawing: &'a str) -> Later<'a, ()> {
        unsupported_later()
    }
}
