use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::operation::UndoOffer;
use crate::message::{Message, Method, Party};
use crate::names::{HandlerId, ViewId};
use crate::view::{StripButton, few_buttons};

pub const METHODS: &[Method] = &[
    Method::notice::<ShowStrip>(),
    Method::notice::<StripGone>(),
    Method::notice::<StripSize>(),
];

/// The window of the strip is never higher than this, in the pixels of its page.
/// What does not fit then scrolls.
pub const HIGHEST_STRIP: u32 = 192;

/// Says how something went after the launcher was hidden. The strip replaces the
/// one before, goes away after 8 seconds and never takes the keyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ShowStrip {
    pub message: String,
    pub undo: Option<UndoOffer>,
    /// Never together with `undo`, which only our own actions have.
    pub offer: Option<StripOffer>,
}

/// What the short message of an extension lets the person do. A press takes the
/// strip away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StripOffer {
    pub view: ViewId,
    /// From `window.say`.
    pub number: u32,
    /// At most `MOST_BUTTONS`.
    #[serde(deserialize_with = "few_buttons")]
    pub buttons: Vec<StripButton>,
}

/// A strip with an `offer` is gone, because the person pressed a button, its
/// time was over or another one came. Sent once for each of them, because the
/// command waits for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct StripGone {
    pub view: ViewId,
    pub number: u32,
    pub pressed: Option<HandlerId>,
}

/// The height that everything in the strip needs, in the pixels of its page. Sent
/// after each `strip.show`, once it is drawn. The launcher gives the window the
/// height from `allowed` and keeps its lower edge where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StripSize {
    pub height: u32,
}

impl StripSize {
    pub fn allowed(&self) -> u32 {
        self.height.min(HIGHEST_STRIP)
    }
}

impl Message for ShowStrip {
    const METHOD: &'static str = "strip.show";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for StripGone {
    const METHOD: &'static str = "strip.gone";
    const SENDERS: &'static [Party] = &[Party::StripWindow];
}

impl Message for StripSize {
    const METHOD: &'static str = "strip.size";
    const SENDERS: &'static [Party] = &[Party::StripWindow];
}
