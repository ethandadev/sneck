use super::{CloseResult, Later, unsupported_later};
use crate::action::{Target, TargetKind};
use crate::value::Timestamp;

/// Process ids are used again, so only the id together with the start time
/// means one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessInfo {
    pub id: u32,
    pub started_at: Timestamp,
    pub name: String,
    pub path: Option<String>,
    /// Part of the system or of Sneck. There is no button to stop it, and `stop`
    /// refuses it.
    pub protected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopHow {
    /// Asks it to end, so that it can still save.
    Ask,
    /// Ends it at once.
    Force,
}

impl ProcessInfo {
    pub fn target(&self) -> Target {
        let target = Target::new(TargetKind::Process, self.id.to_string(), &self.name)
            .fact("started_at", self.started_at);
        match &self.path {
            Some(path) => target.show(path),
            None => target,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessLoad {
    pub process: ProcessInfo,
    /// Thousandths of one core, so 1,000 is one busy core.
    pub processor: u32,
    pub memory_bytes: u64,
}

pub trait Processes: Send + Sync {
    /// Nothing if no such process runs.
    fn info(&self, _id: u32) -> Later<'_, Option<ProcessInfo>> {
        unsupported_later()
    }

    /// Measures for about 2 seconds. In no order.
    fn load(&self) -> Later<'_, Vec<ProcessLoad>> {
        unsupported_later()
    }

    /// Ends exactly this process, after comparing the start time once more.
    fn stop<'a>(&'a self, _process: &'a ProcessInfo, _how: StopHow) -> Later<'a, CloseResult> {
        unsupported_later()
    }
}
