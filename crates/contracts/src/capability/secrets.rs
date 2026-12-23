use super::{Later, unsupported_later};
use crate::names::KeyId;

/// Everything Sneck keeps in the Mac login keychain or in Windows Credential
/// Manager.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SecretName {
    /// Each database has its own key, so that starting fresh never writes over
    /// the key of the old file.
    DatabaseKey(KeyId),
    AiKey,
}

/// Bytes that never show up in a log or in a message.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub Vec<u8>);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(hidden)")
    }
}

pub trait SecretStore: Send + Sync {
    /// Nothing only if the system says that there is no such secret. Every
    /// other trouble is an error, because the person can do something about it.
    /// See `storage::opening` for what a missing key means.
    fn get<'a>(&'a self, _name: &'a SecretName) -> Later<'a, Option<Secret>> {
        unsupported_later()
    }

    fn set<'a>(&'a self, _name: &'a SecretName, _secret: Secret) -> Later<'a, ()> {
        unsupported_later()
    }

    /// Deleting one that is not there is not an error.
    fn delete<'a>(&'a self, _name: &'a SecretName) -> Later<'a, ()> {
        unsupported_later()
    }
}
