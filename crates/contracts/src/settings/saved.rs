use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::{SettingsError, VERSION, parse, version_of};
use crate::names::{AppId, ContentHash, ItemKey, RecordId};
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
#[derive(Debug, Clone, PartialEq)]
pub enum Saved<T> {
    Entry(Entry<T>),
    /// Something this build cannot use. It is written back as it was.
    Kept(Value),
}

/// The person can write entries by hand, without an id and a stamp. Give them
/// both before the file is written the next time.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Entry<T> {
    pub id: Option<RecordId>,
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
    /// `{text}` in it stands for what is typed after the title, which goes in
    /// percent-encoded. `LinkKind::of_template` says whether it can work at all,
    /// and `LinkKind::of` the finished link whether the person may open it and how
    /// far that reaches.
    pub link: String,
    /// The app that opens it. The usual one does if this computer does not have
    /// it, because the file can come from another computer.
    #[serde(default)]
    pub with: Option<AppId>,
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

impl<T: Serialize + DeserializeOwned> Entry<T> {
    /// What the stamp of this entry has to hold.
    pub fn content_hash(&self) -> Result<ContentHash, SettingsError> {
        Ok(ContentHash::of(&self.as_in_the_file()?))
    }

    /// Made or changed outside of Sneck since it was stamped.
    pub fn needs_stamp(&self) -> bool {
        match (&self.stamp, self.content_hash()) {
            (Some(stamp), Ok(now)) => stamp.content != now,
            _ => true,
        }
    }

    /// One table without the id and the stamp. A field at its default is left
    /// out, because a version that does not know the field cannot add it. So all
    /// versions write and hash the same table.
    ///
    /// One case is left: a person adds a field by hand that this version does not
    /// know, with just the value that a newer one has as its default. The newer
    /// one leaves it out, so there the entry needs a new stamp once.
    fn as_in_the_file(&self) -> Result<Table, SettingsError> {
        let whole = table_of(&self.content)?;
        let mut table = whole.clone();
        for key in whole.keys() {
            let mut shorter = table.clone();
            shorter.remove(key);
            let read: Result<T, _> = shorter.clone().try_into();
            if read.is_ok_and(|content| table_of(&content).is_ok_and(|again| again == whole)) {
                table = shorter;
            }
        }
        for (key, value) in &self.other {
            if !whole.contains_key(key) {
                table.insert(key.clone(), value.clone());
            }
        }
        Ok(table)
    }

    fn to_table(&self) -> Result<Table, SettingsError> {
        let mut table = Table::new();
        if let Some(id) = &self.id {
            table.insert("id".to_owned(), id.as_str().into());
        }
        if let Some(stamp) = &self.stamp {
            table.insert("stamp".to_owned(), table_of(stamp)?.into());
        }
        table.extend(self.as_in_the_file()?);
        Ok(table)
    }
}

fn table_of(value: &impl Serialize) -> Result<Table, SettingsError> {
    Table::try_from(value).map_err(|error| SettingsError::BadValue(error.to_string()))
}

/// Reads one entry. Serde has no dates and makes texts of them on the way into
/// `other`, so what this build does not know comes from the file itself.
fn entry_of<T: DeserializeOwned>(item: &Value) -> Option<Entry<T>> {
    let mut entry: Entry<T> = item.clone().try_into().ok()?;
    for (key, value) in &mut entry.other {
        value.clone_from(item.get(key)?);
    }
    Some(entry)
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
                .map(|item| entry_of(&item).map_or(Saved::Kept(item), Saved::Entry))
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
        let items: Result<Vec<Value>, _> = self
            .items
            .iter()
            .map(|item| match item {
                Saved::Entry(entry) => entry.to_table().map(Value::Table),
                Saved::Kept(value) => Ok(value.clone()),
            })
            .collect();
        let mut table = self.other.clone();
        table.insert("items".to_owned(), items?.into());
        Ok(table.to_string())
    }
}
