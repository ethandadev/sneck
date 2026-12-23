//! What is remembered between two starts of the test app, and the result file.
//!
//! The update test replaces the app while the visit goes on, so the results must
//! survive that. Finishing the visit removes everything here.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::outcome::{Outcome, Verdict};
use crate::plan::{System, Test};

/// What build A was allowed to do. Build B has to be allowed the same.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Granted {
    pub build: String,
    pub accessibility: bool,
    pub automation: bool,
    /// The test key in the keychain. It opens nothing.
    pub key: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub outcomes: BTreeMap<Test, Outcome>,
    pub granted: Option<Granted>,
}

pub struct Store {
    folder: PathBuf,
    result: PathBuf,
}

impl Store {
    pub fn new(folder: PathBuf, home: &Path) -> Self {
        Self {
            folder,
            result: home.join("sneck-visit.txt"),
        }
    }

    /// A folder of our own, made when it is needed.
    pub fn folder(&self) -> io::Result<&Path> {
        std::fs::create_dir_all(&self.folder)?;
        Ok(&self.folder)
    }

    /// Starts over if the file is missing or not ours.
    pub fn load(&self) -> Saved {
        std::fs::read(self.folder.join("visit.json"))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    /// Writes the state and the result file. Each replaces the old one in one step.
    pub fn save(&self, saved: &Saved, result: &str) -> io::Result<()> {
        let folder = self.folder()?;
        let new = folder.join("visit.new");
        std::fs::write(&new, serde_json::to_vec(saved)?)?;
        std::fs::rename(&new, folder.join("visit.json"))?;
        std::fs::write(&new, result)?;
        std::fs::copy(&new, &self.result)?;
        std::fs::remove_file(&new)
    }

    /// Removes everything but the result file.
    pub fn remove(&self) -> io::Result<()> {
        match std::fs::remove_dir_all(&self.folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

impl Saved {
    /// The text for the chat. `system` holds lines such as the system version.
    pub fn result(&self, build: &str, system: &Outcome) -> String {
        let mut lines = vec![format!("Sneck visit, build {build}")];
        lines.push(system.facts().join(", "));
        for test in System::HERE.tests() {
            lines.push(match self.outcomes.get(test) {
                Some(outcome) if outcome.facts().is_empty() => {
                    format!("{}: {}", test.name(), outcome.verdict)
                }
                Some(outcome) => {
                    let facts = outcome.facts().join(", ");
                    format!("{}: {}. {facts}", test.name(), outcome.verdict)
                }
                None => format!("{}: {}", test.name(), Verdict::NotRun),
            });
        }
        lines.push(String::new());
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_survives_an_update_and_nothing_is_left_after_the_visit() {
        let home = tempfile::tempdir().unwrap();
        let store = Store::new(home.path().join("data/visit"), home.path());
        assert_eq!(store.load(), Saved::default());

        let mut saved = Saved::default();
        let outcome = Outcome::passed_if(true).with("node", true);
        saved.outcomes.insert(Test::Programs, outcome);
        saved.granted = Some(Granted {
            build: "0.0.1".to_owned(),
            accessibility: true,
            automation: false,
            key: Some(vec![1, 2, 3]),
        });
        store.save(&saved, "the result").unwrap();
        assert_eq!(store.load(), saved);

        store.remove().unwrap();
        store.remove().unwrap();
        let left: Vec<_> = std::fs::read_dir(home.path().join("data"))
            .unwrap()
            .collect();
        assert!(left.is_empty());
        let result = std::fs::read_to_string(home.path().join("sneck-visit.txt")).unwrap();
        assert_eq!(result, "the result");
    }

    #[test]
    fn a_broken_file_starts_the_visit_over() {
        let home = tempfile::tempdir().unwrap();
        let store = Store::new(home.path().join("visit"), home.path());
        std::fs::write(store.folder().unwrap().join("visit.json"), "{").unwrap();
        assert_eq!(store.load(), Saved::default());
    }

    #[test]
    fn the_result_names_every_test() {
        let mut saved = Saved::default();
        let outcome = Outcome::passed_if(false).with("node", false);
        saved.outcomes.insert(Test::Programs, outcome);
        let system = Outcome::new(Verdict::Info).with("screens", 2_u32);
        let result = saved.result("0.0.1", &system);
        assert!(result.starts_with("Sneck visit, build 0.0.1\nscreens 2\n"));
        assert!(result.contains("\nBundled programs: FAIL. node no\n"));
        assert_eq!(result.lines().count(), 2 + System::HERE.tests().len());
    }
}
