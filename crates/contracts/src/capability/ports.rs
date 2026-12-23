use super::{Later, ProcessInfo, unsupported_later};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortUse {
    pub port: u16,
    pub protocol: Protocol,
    /// Where it listens, such as `127.0.0.1` and `::1`, or `0.0.0.0` for
    /// everywhere. One process has all of its addresses in one entry.
    pub addresses: Vec<String>,
    /// Reachable from other computers, not only from this one.
    pub open_to_network: bool,
    pub owner: PortOwner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortOwner {
    Process(ProcessInfo),
    /// Something uses the port, but the system does not say what.
    Hidden,
    /// Windows keeps the port back, so nobody can use it.
    Reserved,
}

pub trait Ports: Send + Sync {
    /// Everything that listens on this port. Empty if it is free.
    fn users(&self, _port: u16) -> Later<'_, Vec<PortUse>> {
        unsupported_later()
    }
}
