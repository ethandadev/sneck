//! What is kept, where, for how long, and how the format moves forward.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::{Target, TargetKind};
use crate::canonical;
use crate::capability::{Answer, Missing, Secret};
use crate::names::{ContentHash, DeviceId, KeyId, RecordId};
use crate::task::BoxFuture;
use crate::value::{Json, Timestamp};

/// Files in Sneck's own data folder. The settings folder is separate, because
/// the person chooses it. See `settings`.
pub mod files {
    pub const DATABASE: &str = "sneck.db";
    /// Which key opens the database, as a `KeyFile` in JSON. A database without
    /// this file next to it cannot be opened, so copy and move both together.
    pub const KEY: &str = "sneck.key";
    /// One file per clipboard image, named by its record id and locked with the
    /// key of the database.
    pub const IMAGES: &str = "images";
    /// One folder for each `Backup`, with a copy of the database and of its key
    /// file. Images are not copied, so one can be missing after a restore.
    pub const BACKUPS: &str = "backups";
    /// What Start fresh put aside, in one folder each time: the database, its
    /// key file and the images. Sneck never deletes any of it.
    pub const OLD: &str = "old";
    /// This computer's random id and where the settings folder is.
    pub const THIS_COMPUTER: &str = "this-computer.toml";
}

/// How many daily backups stay. One made before an upgrade does not count and
/// stays until the person deletes it.
pub const BACKUPS_KEPT: usize = 3;

/// Which key opens the database next to it. It stands there in plain text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyFile {
    pub version: u32,
    /// Finds the key in the system. See `SecretName::DatabaseKey`.
    pub key: KeyId,
    /// The same key, locked with the recovery code. `version` says how.
    pub locked_key: String,
}

/// A copy of the database. `day` is written as `2026-12-23`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Backup {
    Daily { day: String },
    BeforeUpgrade { from: u32, day: String },
}

impl Backup {
    pub fn folder(&self) -> String {
        match self {
            Self::Daily { day } => format!("daily-{day}"),
            Self::BeforeUpgrade { from, day } => format!("version-{from}-{day}"),
        }
    }

    /// Nothing for a folder that Sneck did not make.
    pub fn from_folder(name: &str) -> Option<Self> {
        let is_day = |text: &str| {
            text.len() == 10
                && text.bytes().enumerate().all(|(at, byte)| match at {
                    4 | 7 => byte == b'-',
                    _ => byte.is_ascii_digit(),
                })
        };
        let backup = match name.strip_prefix("daily-") {
            Some(day) => Self::Daily {
                day: day.to_owned(),
            },
            None => {
                let (from, day) = name.strip_prefix("version-")?.split_once('-')?;
                Self::BeforeUpgrade {
                    from: from.parse().ok()?,
                    day: day.to_owned(),
                }
            }
        };
        let (Self::Daily { day } | Self::BeforeUpgrade { day, .. }) = &backup;
        (is_day(day) && backup.folder() == name).then_some(backup)
    }
}

/// What to do about the database when Sneck starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// There was never one here. Make a key, a key file and a database, both
    /// files under other names first, and give them their real names only when
    /// both are complete. A key file that is left alone looks like lost data.
    FirstRun,
    Open(Secret),
    /// Make nothing and touch nothing. The person decides.
    Stop(StoreError),
}

/// What is in the data folder when Sneck starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Found {
    pub database: bool,
    /// Also one that cannot be read.
    pub key_file: bool,
    pub backups: bool,
}

/// Only a folder without any trace of earlier data gets a new key. `key` is the
/// answer of the system for the id in the key file, or `Ok(None)` if there is no
/// such file or no id in it.
pub fn opening(found: Found, key: Answer<Option<Secret>>) -> Opening {
    let locked = |key| Opening::Stop(StoreError::Locked { key });
    match key {
        _ if found == Found::default() => Opening::FirstRun,
        _ if !found.database => Opening::Stop(StoreError::Gone),
        Ok(Some(key)) => Opening::Open(key),
        Ok(None) => locked(KeyTrouble::Missing),
        Err(_) => locked(KeyTrouble::Refused),
    }
}

/// One kind of record in the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Collection {
    Journal,
    Chats,
    Clipboard,
    ExtensionData,
    NetworkLog,
    SearchHistory,
    Plant,
    Rates,
    Reminders,
    /// Old and new names, so that action 43 can be undone.
    RenameUndo,
    SavedLists,
    Timers,
    ToDos,
    TrackedTime,
    /// The volume and microphone state before Sneck changed it.
    VolumeUndo,
    /// The last forecast for each place.
    Weather,
    WeatherPlaces,
}

/// How long a record stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    UntilDeleted,
    /// Until it is replaced or no longer needed.
    WhileUseful,
    Days(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionRules {
    /// May sync to another computer one day. Its records carry a `SyncStamp`.
    pub syncs: bool,
    pub keep: Keep,
}

impl Collection {
    pub const ALL: &[Self] = &[
        Self::Journal,
        Self::Chats,
        Self::Clipboard,
        Self::ExtensionData,
        Self::NetworkLog,
        Self::SearchHistory,
        Self::Plant,
        Self::Rates,
        Self::Reminders,
        Self::RenameUndo,
        Self::SavedLists,
        Self::Timers,
        Self::ToDos,
        Self::TrackedTime,
        Self::VolumeUndo,
        Self::Weather,
        Self::WeatherPlaces,
    ];

    pub const fn rules(self) -> CollectionRules {
        let (syncs, keep) = match self {
            Self::Journal => (false, Keep::Days(30)),
            Self::Chats => (false, Keep::Days(30)),
            Self::Clipboard => (false, Keep::UntilDeleted),
            Self::ExtensionData => (false, Keep::UntilDeleted),
            Self::NetworkLog => (false, Keep::Days(30)),
            Self::SearchHistory => (false, Keep::UntilDeleted),
            Self::Plant => (true, Keep::UntilDeleted),
            Self::Rates => (false, Keep::WhileUseful),
            Self::Reminders => (true, Keep::UntilDeleted),
            Self::RenameUndo => (false, Keep::WhileUseful),
            Self::SavedLists => (true, Keep::UntilDeleted),
            Self::Timers => (false, Keep::WhileUseful),
            Self::ToDos => (true, Keep::UntilDeleted),
            Self::TrackedTime => (true, Keep::UntilDeleted),
            Self::VolumeUndo => (false, Keep::WhileUseful),
            Self::Weather => (false, Keep::WhileUseful),
            Self::WeatherPlaces => (true, Keep::UntilDeleted),
        };
        CollectionRules { syncs, keep }
    }
}

/// Put on everything that may sync later, from the first version on. Of two
/// edits the one with the greater stamp wins, on every computer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SyncStamp {
    /// One more than the highest order that computer had seen.
    pub order: u64,
    /// The computer that made the last edit.
    pub device: DeviceId,
    /// Of the entry without its id and its stamp. If it does not match, somebody
    /// edited the file by hand, and the entry needs a new stamp. Every version of
    /// Sneck gets the same one for the same entry. See `Entry::content_hash`.
    pub content: ContentHash,
    /// Set for a deleted one, which stays for a while so that the other
    /// computers hear about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<Timestamp>,
}

impl ContentHash {
    pub fn of(content: &impl Serialize) -> Self {
        Self::from_hash(&canonical::hash("sneck content 1", content))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub id: RecordId,
    /// Counts the changes of this record, from 1.
    pub version: u64,
    pub changed_at: Timestamp,
    /// Set for a collection that syncs, and only there.
    pub stamp: Option<SyncStamp>,
    pub body: Json,
}

impl Record {
    /// The version is a fact, so another change in the meantime stops the call.
    pub fn target(&self, collection: Collection, name: impl Into<String>) -> Target {
        let mut target = Self::target_of(collection, &self.id).fact("version", self.version);
        target.name = name.into();
        target
    }

    pub(crate) fn target_of(collection: Collection, id: &RecordId) -> Target {
        Target::new(TargetKind::Record, format!("{collection:?}/{id}"), "")
    }
}

/// One change of one record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordChange {
    pub collection: Collection,
    pub id: RecordId,
    /// The version it must still have, or 0 if it must not be there yet. Without
    /// it the change is made in any case.
    pub expected: Option<u64>,
    /// Nothing deletes the record. Deleting one that is not there is not an
    /// error.
    pub body: Option<Json>,
}

/// Small records of the built-in actions. Clipboard history, chats and search
/// need more than this and get their own interfaces in the storage crate.
pub trait Records: Send + Sync {
    /// Nothing for a deleted record.
    fn get<'a>(&'a self, collection: Collection, id: &'a RecordId) -> Stored<'a, Option<Record>>;

    /// Every record that is not deleted, oldest change first.
    fn list(&self, collection: Collection) -> Stored<'_, Vec<Record>>;

    /// Makes all of these changes or none of them, and returns the version that
    /// each record has then, or 0 for a deleted one. `Outdated` if a record is
    /// not at its expected version. The store sets the time and the stamp.
    fn change(&self, changes: Vec<RecordChange>) -> Stored<'_, Vec<u64>>;

    /// Adds a record or replaces the one with this id.
    fn put(&self, collection: Collection, id: RecordId, body: Json) -> Stored<'_, Vec<u64>> {
        self.change(vec![RecordChange {
            collection,
            id,
            expected: None,
            body: Some(body),
        }])
    }
}

pub type Stored<'a, T> = BoxFuture<'a, Result<T, StoreError>>;

fn no_store<'a, T: Send + 'a>() -> Stored<'a, T> {
    Box::pin(std::future::ready(Err(StoreError::Failed {
        message: "Nothing can be saved from here".to_owned(),
    })))
}

impl Records for Missing {
    fn get<'a>(&'a self, _collection: Collection, _id: &'a RecordId) -> Stored<'a, Option<Record>> {
        no_store()
    }

    fn list(&self, _collection: Collection) -> Stored<'_, Vec<Record>> {
        no_store()
    }

    fn change(&self, _changes: Vec<RecordChange>) -> Stored<'_, Vec<u64>> {
        no_store()
    }
}

/// Why nothing can be read or written. Search and actions go on without it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum StoreError {
    /// Never make a new key here and never touch the file. Offer Retry, Enter
    /// recovery code and Start fresh.
    #[error("Your saved data is locked: {key}")]
    Locked { key: KeyTrouble },
    /// The database is not where it was, but its key file or a backup still is.
    /// Make no new one. Offer Retry, the last backup and Start fresh.
    #[error("Your saved data is gone")]
    Gone,
    #[error("Your saved data comes from a newer version of Sneck")]
    Newer { found: u32, known: u32 },
    #[error("Your saved data is damaged")]
    Damaged,
    #[error("The disk is full")]
    DiskFull,
    /// A record was changed in the meantime. Nothing was saved.
    #[error("This was changed in the meantime")]
    Outdated,
    #[error("{message}")]
    Failed { message: String },
}

/// What is wrong with the database key. None of these ever leads to a new key.
/// See `opening`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(rename_all = "kebab-case")]
pub enum KeyTrouble {
    #[error("the key is missing")]
    Missing,
    #[error("the system did not hand over the key")]
    Refused,
    #[error("the key does not fit")]
    Wrong,
}

/// One change of format. `to` is the version it leads to, one more than before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Upgrade {
    pub to: u32,
    pub name: &'static str,
}

/// Picks the upgrades to run, in order. An empty list means that nothing is to
/// be done. Otherwise make a backup first, then run all of them and the new
/// version number in one transaction.
///
/// `known` must hold 1, 2, 3 and so on without a gap, which a test checks where
/// the list is kept. There is no way back to an older version.
pub fn upgrades_from(found: u32, known: &[Upgrade]) -> Result<&[Upgrade], StoreError> {
    if let Some(wrong) = (1..).zip(known).find(|(number, next)| next.to != *number) {
        return Err(StoreError::Failed {
            message: format!(
                "Upgrade {:?} should lead to version {}",
                wrong.1.name, wrong.0
            ),
        });
    }
    known
        .get(found as usize..)
        .ok_or_else(|| StoreError::Newer {
            found,
            known: u32::try_from(known.len()).unwrap_or(u32::MAX),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::CapabilityError;

    const KNOWN: [Upgrade; 3] = [
        Upgrade {
            to: 1,
            name: "first tables",
        },
        Upgrade {
            to: 2,
            name: "to-do order",
        },
        Upgrade {
            to: 3,
            name: "rates",
        },
    ];

    #[test]
    fn upgrades_run_forward_from_any_older_version() {
        assert_eq!(upgrades_from(0, &KNOWN), Ok(&KNOWN[..]));
        assert_eq!(upgrades_from(2, &KNOWN), Ok(&KNOWN[2..]));
        assert_eq!(upgrades_from(3, &KNOWN), Ok(&KNOWN[3..]));
    }

    #[test]
    fn a_newer_database_is_refused() {
        assert_eq!(
            upgrades_from(4, &KNOWN),
            Err(StoreError::Newer { found: 4, known: 3 })
        );
        assert!(upgrades_from(u32::MAX, &KNOWN).is_err());
    }

    #[test]
    fn a_gap_or_a_repeated_number_is_refused() {
        let gap = [KNOWN[0], KNOWN[2]];
        let twice = [KNOWN[0], KNOWN[1], KNOWN[1]];
        assert!(upgrades_from(0, &gap).is_err());
        assert!(upgrades_from(0, &twice).is_err());
    }

    #[test]
    fn only_an_untouched_folder_gets_a_new_key() {
        let key = || Ok(Some(Secret(vec![7; 32])));
        let refused = || Err(CapabilityError::Blocked("locked".into()));
        let locked = |key| Opening::Stop(StoreError::Locked { key });
        let gone = Opening::Stop(StoreError::Gone);

        let found = |database, key_file, backups| Found {
            database,
            key_file,
            backups,
        };

        let open = Opening::Open(Secret(vec![7; 32]));
        assert_eq!(
            opening(found(false, false, false), Ok(None)),
            Opening::FirstRun
        );
        assert_eq!(opening(found(true, true, true), key()), open);
        assert_eq!(opening(found(true, true, false), key()), open);
        let missing = locked(KeyTrouble::Missing);
        assert_eq!(opening(found(true, false, false), Ok(None)), missing);
        assert_eq!(opening(found(true, true, false), Ok(None)), missing);
        let not_given = locked(KeyTrouble::Refused);
        assert_eq!(opening(found(true, true, true), refused()), not_given);

        // The key file says that there was a database, also after its key was
        // lost.
        for key in [key(), Ok(None), refused()] {
            assert_eq!(opening(found(false, true, false), key.clone()), gone);
            assert_eq!(opening(found(false, true, true), key.clone()), gone);
        }
        assert_eq!(opening(found(false, false, true), Ok(None)), gone);
    }

    #[test]
    fn a_backup_is_known_by_its_folder() {
        let day = || "2026-12-23".to_owned();
        for (backup, folder) in [
            (Backup::Daily { day: day() }, "daily-2026-12-23"),
            (
                Backup::BeforeUpgrade {
                    from: 7,
                    day: day(),
                },
                "version-7-2026-12-23",
            ),
        ] {
            assert_eq!(backup.folder(), folder);
            assert_eq!(Backup::from_folder(folder), Some(backup));
        }
        for other in ["daily-", "daily-2026-1-1", "version-07-2026-12-23", "notes"] {
            assert_eq!(Backup::from_folder(other), None, "{other}");
        }
    }

    #[test]
    fn two_computers_agree_which_edit_wins() {
        let stamp = |order, device: &'static str, text: &str| SyncStamp {
            order,
            device: DeviceId::fixed(device),
            content: ContentHash::of(&text),
            deleted_at: None,
        };
        assert!(stamp(2, "a", "x") > stamp(1, "b", "x"));
        assert!(stamp(2, "b", "x") > stamp(2, "a", "x"));
        let (one, other) = (stamp(2, "a", "x"), stamp(2, "a", "y"));
        assert_ne!(one.cmp(&other), std::cmp::Ordering::Equal);
    }

    #[test]
    fn every_kind_of_record_is_in_the_list() {
        let error = serde_json::from_str::<Collection>("\"?\"").unwrap_err();
        // The error lists every name between backticks, after the wrong one.
        let names = error.to_string().matches('`').count() / 2 - 1;
        assert_eq!(names, Collection::ALL.len());
    }

    #[test]
    fn private_history_never_syncs() {
        for collection in [
            Collection::Journal,
            Collection::Chats,
            Collection::Clipboard,
            Collection::ExtensionData,
            Collection::NetworkLog,
            Collection::SearchHistory,
        ] {
            assert!(!collection.rules().syncs, "{collection:?}");
        }
    }
}
