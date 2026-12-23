//! A key in the keychain that opens nothing. It shows whether an updated Sneck
//! can still read what the version before saved.

use security_framework::os::macos::keychain::SecKeychain;
use security_framework::passwords;

const SERVICE: &str = "sneck.launcher.visit";
const ACCOUNT: &str = "test key";

pub fn save(key: &[u8]) -> bool {
    passwords::set_generic_password(SERVICE, ACCOUNT, key).is_ok()
}

/// Reads the key without letting macOS ask the owner anything. If it would have
/// to ask, reading fails instead.
pub fn read_quietly() -> Result<Vec<u8>, i32> {
    let quiet = SecKeychain::disable_user_interaction();
    let key = match &quiet {
        Ok(_) => passwords::get_generic_password(SERVICE, ACCOUNT),
        Err(error) => Err(*error),
    };
    key.map_err(|error| error.code())
}

pub fn remove() -> bool {
    /// The answer if there is no such key.
    const NOT_FOUND: i32 = -25300;
    match passwords::delete_generic_password(SERVICE, ACCOUNT) {
        Err(error) => error.code() == NOT_FOUND,
        Ok(()) => true,
    }
}
