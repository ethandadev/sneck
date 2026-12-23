use super::{Answer, Later, RunningApp, unsupported, unsupported_later};
use crate::action::{Target, TargetKind};
use crate::names::DeviceName;

/// A speaker or a microphone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundDevice {
    pub id: DeviceName,
    pub name: String,
    /// 0 to 100. Nothing if the device does not say.
    pub volume: Option<u8>,
    pub muted: Option<bool>,
    pub can_set_volume: bool,
    pub mute: MuteKind,
}

/// What a mute of this device is worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteKind {
    /// It has none. The lowest volume is not a mute.
    None,
    /// The system mutes it, or does not say how it is done. An app that has the
    /// device for itself can still hear it.
    Software,
    /// The device cuts the sound itself.
    Hardware,
}

impl SoundDevice {
    /// The volume is no fact. A louder speaker is still the same target.
    pub fn target(&self) -> Target {
        Target::new(TargetKind::Device, self.id.as_str(), &self.name)
    }
}

pub trait AudioOutput: Send + Sync {
    fn current(&self) -> Later<'_, SoundDevice> {
        unsupported_later()
    }

    /// Returns the device as it is afterwards, because it may round.
    fn set_volume<'a>(&'a self, _device: &'a DeviceName, _volume: u8) -> Later<'a, SoundDevice> {
        unsupported_later()
    }

    fn set_muted<'a>(&'a self, _device: &'a DeviceName, _muted: bool) -> Later<'a, SoundDevice> {
        unsupported_later()
    }
}

/// An app that listens right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicrophoneUse {
    /// Nothing if the system does not say which one.
    pub device: Option<DeviceName>,
    pub app: RunningApp,
}

pub trait Microphone: Send + Sync {
    /// Every default microphone, each once. Windows can have another one for
    /// calls. An app can still use one that is not here.
    fn defaults(&self) -> Later<'_, Vec<SoundDevice>> {
        unsupported_later()
    }

    /// Returns the device as it is afterwards, because it may round.
    fn set_volume<'a>(&'a self, _device: &'a DeviceName, _volume: u8) -> Later<'a, SoundDevice> {
        unsupported_later()
    }

    fn set_muted<'a>(&'a self, _device: &'a DeviceName, _muted: bool) -> Later<'a, SoundDevice> {
        unsupported_later()
    }

    /// The apps the system knows of. Never take an empty list as a promise that
    /// nobody listens.
    fn in_use(&self) -> Later<'_, Vec<MicrophoneUse>> {
        unsupported_later()
    }

    /// Calls back with all default microphones when one of them changes, from
    /// any thread, for as long as the launcher runs.
    fn watch(&self, _on_change: Box<dyn Fn(Vec<SoundDevice>) + Send + Sync>) -> Answer<()> {
        unsupported()
    }
}

pub trait Sounds: Send + Sync {
    /// Plays sound that Sneck made: one channel, 48,000 samples a second. Ends
    /// when the sound does, and stops it when dropped. Never changes the volume.
    fn play(&self, _samples: Vec<f32>) -> Later<'_, ()> {
        unsupported_later()
    }
}
