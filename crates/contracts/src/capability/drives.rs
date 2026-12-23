use super::{Later, unsupported_later};
use crate::action::{Target, TargetKind};
use crate::names::DeviceName;

/// One device that can be ejected, with every volume on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    pub id: DeviceName,
    pub name: String,
    pub volumes: Vec<Volume>,
    /// Built like a drive inside the computer, so it is ejected only when the
    /// person picks exactly this one.
    pub may_be_internal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    /// `/Volumes/Photos` or `E:\`.
    pub path: String,
    /// It locks again when it is ejected.
    pub encrypted: bool,
}

impl Drive {
    pub fn target(&self) -> Target {
        let paths: Vec<_> = self.volumes.iter().map(|one| one.path.as_str()).collect();
        Target::new(TargetKind::Drive, self.id.as_str(), &self.name)
            .fact("volumes", paths)
            .fact("may_be_internal", self.may_be_internal)
    }
}

pub trait Drives: Send + Sync {
    /// Only drives that can be ejected.
    fn external(&self) -> Later<'_, Vec<Drive>> {
        unsupported_later()
    }

    /// Never forces it. If something still uses the drive, the answer is
    /// `Blocked` and names the app when the system tells.
    fn eject<'a>(&'a self, _drive: &'a Drive) -> Later<'a, ()> {
        unsupported_later()
    }
}
