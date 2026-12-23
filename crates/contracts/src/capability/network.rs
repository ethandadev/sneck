use super::{Later, unsupported_later};

/// What action 39 shows. It is read from the system without sending anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkState {
    /// The one in use comes first.
    pub interfaces: Vec<NetworkInterface>,
    /// Those that belong to no single interface.
    pub dns_servers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkInterface {
    /// The name the system shows, such as "Wi-Fi", never the name of the
    /// network.
    pub name: String,
    pub addresses: Vec<String>,
    pub routers: Vec<String>,
    pub dns_servers: Vec<String>,
}

pub trait NetworkDetails: Send + Sync {
    /// Only interfaces that are connected.
    fn state(&self) -> Later<'_, NetworkState> {
        unsupported_later()
    }
}
