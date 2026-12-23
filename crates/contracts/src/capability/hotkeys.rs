use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Later, unsupported_later};

/// A key with the keys held down for it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct KeyCombo {
    pub held: BTreeSet<Modifier>,
    /// One character without Shift, such as `k` or `/`, or a name: `space`,
    /// `enter`, `tab`, `escape`, `backspace`, `delete`, `up`, `down`, `left`,
    /// `right`, `home`, `end`, `page-up`, `page-down`, `f1` to `f24`.
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Modifier {
    /// Command on a Mac.
    Command,
    /// Control on both systems.
    Control,
    /// Option on a Mac, Alt on Windows.
    Option,
    Shift,
    /// The Windows key.
    Windows,
}

impl KeyCombo {
    pub fn is_valid(&self) -> bool {
        const NAMED: [&str; 14] = [
            "space",
            "enter",
            "tab",
            "escape",
            "backspace",
            "delete",
            "up",
            "down",
            "left",
            "right",
            "home",
            "end",
            "page-up",
            "page-down",
        ];
        let function_key = self
            .key
            .strip_prefix('f')
            .and_then(|number| number.parse::<u8>().ok())
            .is_some_and(|number| (1..=24).contains(&number) && !self.key.starts_with("f0"));
        let mut characters = self.key.chars();
        let one_character = characters.next().is_some_and(|character| {
            !character.is_whitespace() && !character.is_control() && !character.is_uppercase()
        }) && characters.next().is_none();
        one_character || function_key || NAMED.contains(&self.key.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HotkeyId(pub u32);

/// Runs on every press, from any thread, and returns quickly.
pub type OnPress = Box<dyn Fn() + Send + Sync>;

pub trait Hotkeys: Send + Sync {
    /// Works while any app is in front. A combination that another app holds is
    /// `Blocked`. The caller says so and asks for another one.
    fn register<'a>(&'a self, _keys: &'a KeyCombo, _on_press: OnPress) -> Later<'a, HotkeyId> {
        unsupported_later()
    }

    fn unregister(&self, _id: HotkeyId) -> Later<'_, ()> {
        unsupported_later()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_keys_are_valid() {
        let valid = |key: &str| {
            KeyCombo {
                held: BTreeSet::from([Modifier::Option]),
                key: key.to_owned(),
            }
            .is_valid()
        };
        for good in ["k", "/", "1", "f", "f1", "f24", "space", "page-down", "é"] {
            assert!(valid(good), "{good}");
        }
        for bad in ["", "K", " ", "kk", "f0", "f01", "f25", "Space", "\n"] {
            assert!(!valid(bad), "{bad}");
        }
    }
}
