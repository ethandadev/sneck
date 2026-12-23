use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::capability::OverlayRequest;
use crate::message::{Message, Method, Party};

pub const METHODS: &[Method] = &[Method::notice::<DrawOverlay>()];

/// Starts the drawing. The launcher closes the window when the time is over,
/// whether or not anything was drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DrawOverlay {
    pub overlay: OverlayRequest,
}

impl Message for DrawOverlay {
    const METHOD: &'static str = "overlay.draw";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}
