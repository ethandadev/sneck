use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::{SettingsError, VERSION, parse, version_of};
use crate::names::{ContentHash, ItemKey, RecordId};
use crate::storage::SyncStamp;

/// `aliases.toml`, `quick-links.toml` or `snippets.toml` in memory. Deleted
/// entries stay for a while with `deleted_at` in their stamp, so that another
/// computer hears about it.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedFile<T> {
    pub items: Vec<Saved<T>>,
    /// Whatever else is in the file, with its version.
    other: Table,
}

/// One bad entry takes nothing away from the others.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Saved<T> {
    Entry(Entry<T>),
    /// Something this build cannot use. It is written back as it was.
    Kept(Value),
}

/// The person can write entries by hand, without an id and a stamp. Give them
/// both before the file is written the next time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry<T> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RecordId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp: Option<SyncStamp>,
    #[serde(flatten)]
    pub content: T,
    /// What a newer version added.
    #[serde(flatten)]
    pub other: Table,
}

/// A word that always puts one item first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alias {
    pub word: String,
    pub item: ItemKey,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickLink {
    pub title: String,
    /// `{text}` in it stands for what is typed after the title.
    pub link: String,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub keywords: Vec<String>,
}

impl<T: Serialize> Entry<T> {
    /// What the stamp of this entry has to hold.
    pub fn content_hash(&self) -> ContentHash {
        ContentHash::of(&(&self.content, &self.other))
    }

    /// Made or changed outside of Sneck since it was stamped.
    pub fn needs_stamp(&self) -> bool {
        self.stamp
            .as_ref()
            .is_none_or(|stamp| stamp.content != self.content_hash())
    }
}

impl<T: Serialize + DeserializeOwned> Default for SavedFile<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Serialize + DeserializeOwned> SavedFile<T> {
    /// For a file that is not there yet.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            other: Table::from_iter([("version".to_owned(), Value::Integer(VERSION.into()))]),
        }
    }

    pub fn parse(text: &str) -> Result<Self, SettingsError> {
        let mut other = parse(text)?;
        version_of(&other)?;
        let items = match other.remove("items") {
            None => Vec::new(),
            Some(Value::Array(items)) => items
                .into_iter()
                .map(|item| match item.clone().try_into() {
                    Ok(entry) => Saved::Entry(entry),
                    Err(_) => Saved::Kept(item),
                })
                .collect(),
            Some(_) => return Err(SettingsError::BadToml("items is not a list".into())),
        };
        Ok(Self { items, other })
    }

    /// Refuses a file that came from a newer version, because it is never
    /// written.
    pub fn to_text(&self) -> Result<String, SettingsError> {
        let found = version_of(&self.other)?;
        if found > VERSION {
            return Err(SettingsError::Newer { found });
        }
        let items = Value::try_from(&self.items)
            .map_err(|error| SettingsError::BadValue(error.to_string()))?;
        let mut table = self.other.clone();
        table.insert("items".to_owned(), items);
        Ok(table.to_string())
    }
}
