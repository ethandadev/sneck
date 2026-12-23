use super::{Later, unsupported_later};

/// What action 37 shows. It has no serial number, computer name or address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputerDetails {
    pub model: Option<String>,
    pub processor: String,
    pub cores: u32,
    pub memory_bytes: u64,
    pub disks: Vec<Disk>,
    /// Empty if there is none, and nothing if the system does not say.
    pub batteries: Option<Vec<Battery>>,
    /// For example "macOS 26.5" or "Windows 11 25H2".
    pub system: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    pub name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Battery {
    pub name: String,
    pub percent: Option<u8>,
    pub charging: bool,
}

pub trait Computer: Send + Sync {
    fn details(&self) -> Later<'_, ComputerDetails> {
        unsupported_later()
    }
}
