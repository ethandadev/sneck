//! What Sneck can ask of the system: one small trait for each capability, one
//! file for each trait. `crates/platform` has a file of the same name for each
//! system and for the fake.
//!
//! Rules that hold for all of them:
//! - A method that may wait for another program or a device is async. The others
//!   answer from memory.
//! - Every method has a body that answers `Unsupported`. A new method therefore
//!   breaks nobody, and each system adds it in its own file. The lint
//!   `clippy::missing_trait_methods` lists what an implementation left out.
//! - An action gets them through `action::Context`, which lets through only what
//!   its catalog entry says. A new method needs a line in `action/guard.rs`.
//! - Nothing is said to have worked unless that was checked. Where it cannot be
//!   checked, the result has a value for "not confirmed".

mod appearance;
mod apps;
mod audio;
mod clipboard;
mod computer;
mod drives;
mod file_manager;
mod files;
mod hotkeys;
mod lock;
mod login_item;
mod network;
mod notifications;
mod overlays;
mod paste;
mod permissions;
mod ports;
mod power;
mod processes;
mod region;
mod screen;
mod secrets;
mod selection;
mod speech;
mod system_index;
mod trash;
mod windows;

pub use appearance::{Appearance, Look, Material, Theme, Themes};
pub use apps::{AppInfo, Apps, CloseResult, OpenTarget, RunningApp};
pub use audio::{AudioOutput, Microphone, MicrophoneUse, MuteKind, SoundDevice, Sounds};
pub use clipboard::{Clipboard, ClipboardContents, ClipboardMarks, Copied, CopyPrivacy};
pub use computer::{Battery, Computer, ComputerDetails, Disk};
pub use drives::{Drive, Drives, Volume};
pub use file_manager::{FileManager, FrontFolder};
pub use files::{
    FileInfo, FileKind, Files, MOMENT_NAME, is_link_file, is_local_path, is_moment_name,
};
pub use hotkeys::{HotkeyId, Hotkeys, KeyCombo, Modifier, OnPress};
pub use lock::{Lock, LockState};
pub use login_item::{LoginItem, LoginItemState};
pub use network::{NetworkDetails, NetworkInterface, NetworkState};
pub use notifications::{Notification, NotificationAnswer, NotificationButton, Notifications};
pub use overlays::{OverFullScreen, OverlayMotion, OverlayRequest, OverlaySize, Overlays};
pub use paste::{Paste, PasteResult};
pub use permissions::{MayAsk, PermissionState, Permissions};
pub use ports::{PortOwner, PortUse, Ports, Protocol};
pub use power::{AwakeRequest, Power, PowerEvent, SessionEnd, SleepStart};
pub use processes::{ProcessInfo, ProcessLoad, Processes, StopHow};
pub use region::{DateOrder, Measures, Region, RegionDetails, Weekday};
pub use screen::{Bitmap, Picked, PickedColor, RecognizedText, ScreenCapture, TextRecognition};
pub use secrets::{Secret, SecretName, SecretStore};
pub use selection::{CopiedSelection, Selected, Selection};
pub use speech::{Speech, SpeechRequest, Voice};
pub use system_index::{FileHit, IndexHits, IndexQuery, SystemIndex};
pub use trash::{Trash, TrashSummary};
pub use windows::{Front, FullScreen, Rect, Screen, WindowInfo, Windows};

use crate::problem::Problem;
use crate::system::{Permission, System};
use crate::task::BoxFuture;

/// Why the system did not do it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CapabilityError {
    /// This system, version or device cannot do it at all.
    #[error("{0}")]
    Unsupported(String),
    #[error("The permission {permission:?} is missing")]
    PermissionMissing {
        permission: Permission,
        /// The app it is missing for, if the system gives it app by app.
        app: Option<AppInfo>,
    },
    /// A policy, another app or another user refused. Trying again later or
    /// closing that app can help.
    #[error("{0}")]
    Blocked(String),
    #[error("{message}")]
    Failed {
        message: String,
        /// The system gave no answer or a doubtful one, so the change may still
        /// have happened. Look before trying again.
        may_have_happened: bool,
    },
}

impl CapabilityError {
    /// Something failed before it changed anything.
    pub fn failed(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
            may_have_happened: false,
        }
    }
}

impl From<CapabilityError> for Problem {
    fn from(error: CapabilityError) -> Self {
        match error {
            CapabilityError::Unsupported(message) => Self::Unsupported { message },
            CapabilityError::PermissionMissing { permission, app } => {
                Self::PermissionMissing { permission, app }
            }
            CapabilityError::Blocked(message) => Self::Blocked { message },
            CapabilityError::Failed {
                message,
                may_have_happened,
            } => Self::Failed {
                message,
                may_have_happened,
            },
        }
    }
}

pub type Answer<T> = Result<T, CapabilityError>;
pub type Later<'a, T> = BoxFuture<'a, Answer<T>>;

fn unsupported<T>() -> Answer<T> {
    Err(CapabilityError::Unsupported(
        "Sneck cannot do this on this computer".to_owned(),
    ))
}

fn unsupported_later<'a, T: Send + 'a>() -> Later<'a, T> {
    Box::pin(std::future::ready(unsupported()))
}

/// All capabilities of one system. A new one needs a line here, one in
/// `Missing`, and one in each platform that has it.
pub trait Platform: Send + Sync {
    fn system(&self) -> System;
    /// For example 26 and 5, or 11 and 25.
    fn version(&self) -> (u32, u32);

    fn appearance(&self) -> &dyn Appearance {
        &Missing
    }
    fn apps(&self) -> &dyn Apps {
        &Missing
    }
    fn audio_output(&self) -> &dyn AudioOutput {
        &Missing
    }
    fn clipboard(&self) -> &dyn Clipboard {
        &Missing
    }
    fn computer(&self) -> &dyn Computer {
        &Missing
    }
    fn drives(&self) -> &dyn Drives {
        &Missing
    }
    fn file_manager(&self) -> &dyn FileManager {
        &Missing
    }
    fn files(&self) -> &dyn Files {
        &Missing
    }
    fn hotkeys(&self) -> &dyn Hotkeys {
        &Missing
    }
    fn lock(&self) -> &dyn Lock {
        &Missing
    }
    fn login_item(&self) -> &dyn LoginItem {
        &Missing
    }
    fn microphone(&self) -> &dyn Microphone {
        &Missing
    }
    fn network(&self) -> &dyn NetworkDetails {
        &Missing
    }
    fn notifications(&self) -> &dyn Notifications {
        &Missing
    }
    fn overlays(&self) -> &dyn Overlays {
        &Missing
    }
    fn paste(&self) -> &dyn Paste {
        &Missing
    }
    fn permissions(&self) -> &dyn Permissions {
        &Missing
    }
    fn ports(&self) -> &dyn Ports {
        &Missing
    }
    fn power(&self) -> &dyn Power {
        &Missing
    }
    fn processes(&self) -> &dyn Processes {
        &Missing
    }
    fn region(&self) -> &dyn Region {
        &Missing
    }
    fn screen_capture(&self) -> &dyn ScreenCapture {
        &Missing
    }
    fn secrets(&self) -> &dyn SecretStore {
        &Missing
    }
    fn selection(&self) -> &dyn Selection {
        &Missing
    }
    fn sounds(&self) -> &dyn Sounds {
        &Missing
    }
    fn speech(&self) -> &dyn Speech {
        &Missing
    }
    fn system_index(&self) -> &dyn SystemIndex {
        &Missing
    }
    fn text_recognition(&self) -> &dyn TextRecognition {
        &Missing
    }
    fn trash(&self) -> &dyn Trash {
        &Missing
    }
    fn windows(&self) -> &dyn Windows {
        &Missing
    }
}

/// Stands in for whatever is not there and answers that it is unsupported.
#[derive(Debug, Clone, Copy)]
pub struct Missing;

impl Appearance for Missing {}
impl Apps for Missing {}
impl AudioOutput for Missing {}
impl Clipboard for Missing {}
impl Computer for Missing {}
impl Drives for Missing {}
impl FileManager for Missing {}
impl Files for Missing {}
impl Hotkeys for Missing {}
impl Lock for Missing {}
impl LoginItem for Missing {}
impl Microphone for Missing {}
impl NetworkDetails for Missing {}
impl Notifications for Missing {}
impl Overlays for Missing {}
impl Paste for Missing {}
impl Permissions for Missing {}
impl Ports for Missing {}
impl Power for Missing {}
impl Processes for Missing {}
impl Region for Missing {}
impl ScreenCapture for Missing {}
impl SecretStore for Missing {}
impl Selection for Missing {}
impl Sounds for Missing {}
impl Speech for Missing {}
impl SystemIndex for Missing {}
impl TextRecognition for Missing {}
impl Trash for Missing {}
impl Windows for Missing {}
