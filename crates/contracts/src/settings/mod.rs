//! The settings files: plain TOML in a folder the person chooses.
//!
//! - Every file has a `version`. One without it is version 1.
//! - What a file has and this build does not know stays in it, also a value it
//!   cannot use. Only the key that is set changes.
//! - A file from a newer version is read as far as it is understood and never
//!   written.
//! - Comments do not survive a change from inside Sneck.

mod known;
mod saved;

pub use known::*;
pub use saved::{Alias, Entry, QuickLink, Saved, SavedFile, Snippet};

use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};
use ts_rs::TS;

use crate::capability::{Answer, Missing};
use crate::typescript::Definitions;
use crate::value::Json;

/// The format this build writes.
pub const VERSION: u32 = 1;

/// Which file a setting is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SettingsFile {
    /// `settings.toml`, the same on every computer that shares the folder.
    Shared,
    /// `computers/<device id>.toml`: hotkeys, paths and what the system keeps
    /// for one computer.
    ThisComputer,
}

/// One setting. Its key is `section.name`, which is `[section]` and `name` in
/// the file.
pub struct Setting<T> {
    pub key: &'static str,
    pub file: SettingsFile,
    pub default: fn() -> T,
    read: Read<T>,
}

/// What to make of a value in the file, given that and the default. A setting
/// that protects something answers with its safe side when it cannot use the
/// value, and that is not always the default.
type Read<T> = fn(&Value, fn() -> T) -> Reading<T>;

impl<T: DeserializeOwned> Setting<T> {
    /// For a setting where a value that cannot be used does no harm.
    const fn new(key: &'static str, file: SettingsFile, default: fn() -> T) -> Self {
        Self {
            key,
            file,
            default,
            read: |value, default| match value.clone().try_into() {
                Ok(value) => Reading::fine(value),
                Err(error) => Reading::bad(default(), error.to_string()),
            },
        }
    }
}

/// A setting without its type, for lists, for the settings window and for
/// TypeScript.
pub trait AnySetting: Sync {
    fn key(&self) -> &'static str;
    fn file(&self) -> SettingsFile;
    fn read(&self, document: &Document) -> Reading<Json>;
    /// Without a value it goes back to its default.
    fn change(&self, document: &mut Document, value: Option<Json>) -> Result<(), SettingsError>;
    /// Adds its type and returns the name of it.
    fn define(&self, definitions: &mut Definitions) -> String;
}

impl<T: TS + Serialize + DeserializeOwned + 'static> AnySetting for Setting<T> {
    fn key(&self) -> &'static str {
        self.key
    }

    fn file(&self) -> SettingsFile {
        self.file
    }

    fn read(&self, document: &Document) -> Reading<Json> {
        let reading = document.get(self);
        let json = serde_json::to_value(&reading.value).unwrap_or_default();
        Reading {
            value: Json(json),
            problem: reading.problem,
        }
    }

    fn change(&self, document: &mut Document, value: Option<Json>) -> Result<(), SettingsError> {
        match value {
            None => document.clear(self.key),
            Some(Json(value)) => {
                let value = serde_json::from_value(value)
                    .map_err(|error| SettingsError::BadValue(error.to_string()))?;
                document.set(self, &value)
            }
        }
    }

    fn define(&self, definitions: &mut Definitions) -> String {
        definitions.add::<T>();
        definitions.name::<T>()
    }
}

/// What the settings are right now. An operation gets them through
/// `Context::setting`. Only the settings window changes one.
pub trait SettingsReader: Send + Sync {
    fn read(&self, setting: &dyn AnySetting) -> Answer<Reading<Json>>;
}

/// Without any file every setting is at its default.
impl SettingsReader for Missing {
    fn read(&self, setting: &dyn AnySetting) -> Answer<Reading<Json>> {
        Ok(setting.read(&Document::new()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("This settings file cannot be read: {0}")]
    BadToml(String),
    #[error("This settings file comes from a newer version of Sneck")]
    Newer { found: u32 },
    #[error("This setting cannot be used: {0}")]
    BadValue(String),
    /// Something else is where this key belongs, and it stays there.
    #[error("{0} cannot be saved, because another setting is in its place")]
    InTheWay(&'static str),
}

/// A value from a file, and what was wrong if something else had to stand in for
/// all or a part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading<T> {
    pub value: T,
    pub problem: Option<String>,
}

impl<T> Reading<T> {
    fn fine(value: T) -> Self {
        Self {
            value,
            problem: None,
        }
    }

    fn bad(value: T, problem: impl Into<String>) -> Self {
        Self {
            value,
            problem: Some(problem.into()),
        }
    }
}

/// One settings file in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    table: Table,
}

/// The version a file says it has.
fn version_of(table: &Table) -> Result<u32, SettingsError> {
    match table.get("version") {
        None => Ok(1),
        Some(Value::Integer(version @ 1..)) => {
            u32::try_from(*version).map_err(|_| SettingsError::BadToml("version".into()))
        }
        Some(_) => Err(SettingsError::BadToml("version is not a number".into())),
    }
}

fn parse(text: &str) -> Result<Table, SettingsError> {
    text.parse()
        .map_err(|error: toml::de::Error| SettingsError::BadToml(error.to_string()))
}

impl Document {
    /// For a file that is not there yet.
    pub fn new() -> Self {
        let version = ("version".to_owned(), Value::Integer(VERSION.into()));
        Self {
            table: Table::from_iter([version]),
        }
    }

    pub fn parse(text: &str) -> Result<Self, SettingsError> {
        let table = parse(text)?;
        version_of(&table)?;
        Ok(Self { table })
    }

    pub fn get<T>(&self, setting: &Setting<T>) -> Reading<T> {
        let mut names: Vec<_> = setting.key.split('.').collect();
        let last = names.pop().unwrap_or_default();
        let mut section = &self.table;
        for name in names {
            section = match section.get(name) {
                Some(Value::Table(section)) => section,
                None => return Reading::fine((setting.default)()),
                Some(_) => {
                    // No setting takes this, so each answers as for any mistake.
                    let unusable = Value::Float(f64::NAN);
                    let safe = (setting.read)(&unusable, setting.default).value;
                    return Reading::bad(safe, format!("{name} is not a section here"));
                }
            };
        }
        match section.get(last) {
            Some(value) => (setting.read)(value, setting.default),
            None => Reading::fine((setting.default)()),
        }
    }

    /// Refuses a value that would be read back as something else.
    pub fn set<T: Serialize>(
        &mut self,
        setting: &Setting<T>,
        value: &T,
    ) -> Result<(), SettingsError> {
        let value =
            Value::try_from(value).map_err(|error| SettingsError::BadValue(error.to_string()))?;
        if let Some(problem) = (setting.read)(&value, setting.default).problem {
            return Err(SettingsError::BadValue(problem));
        }
        self.write(setting.key, Some(value))
    }

    /// Takes the value out of the file, so that the default counts again.
    pub fn clear(&mut self, key: &'static str) -> Result<(), SettingsError> {
        self.write(key, None)
    }

    fn write(&mut self, key: &'static str, value: Option<Value>) -> Result<(), SettingsError> {
        let found = version_of(&self.table)?;
        if found > VERSION {
            return Err(SettingsError::Newer { found });
        }
        let mut names: Vec<_> = key.split('.').collect();
        let last = names.pop().unwrap_or_default();

        // Work on a copy, so that a refusal leaves no empty section behind.
        let mut table = self.table.clone();
        table
            .entry("version")
            .or_insert(Value::Integer(found.into()));
        let mut place = &mut table;
        for name in names {
            if value.is_none() && !place.contains_key(name) {
                return Ok(());
            }
            place = place
                .entry(name)
                .or_insert_with(|| Value::Table(Table::new()))
                .as_table_mut()
                .ok_or(SettingsError::InTheWay(key))?;
        }
        match value {
            Some(value) => place.insert(last.to_owned(), value),
            None => place.remove(last),
        };
        self.table = table;
        Ok(())
    }

    pub fn to_text(&self) -> String {
        self.table.to_string()
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}
