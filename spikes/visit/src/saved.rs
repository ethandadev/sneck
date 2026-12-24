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
    /// See [`crate::update::automation`].
    pub automation: Option<bool>,
    /// The test key in the keychain. It opens nothing.
    pub key: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// Every try of each test, the newest last.
    tries: BTreeMap<Test, Vec<Outcome>>,
    /// The test that is running. If it is there when the app starts, the app ended in
    /// the middle.
    pub running: Option<Test>,
    /// The build that the visit began with.
    pub first_build: Option<String>,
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
    /// Adds a result and keeps the ones before. Skipping is no result, so it counts
    /// only as long as there is no other.
    pub fn record(&mut self, test: Test, outcome: Outcome) {
        let tries = self.tries.entry(test).or_default();
        if outcome.verdict == Verdict::Skipped && !tries.is_empty() {
            return;
        }
        tries.retain(|before| before.verdict != Verdict::Skipped);
        tries.push(outcome);
    }

    pub fn has_run(&self, test: Test) -> bool {
        self.tries.contains_key(&test)
    }

    /// How the last try went, and how many there were.
    pub fn last(&self, test: Test) -> Option<(Verdict, usize)> {
        let tries = self.tries.get(&test)?;
        Some((tries.last()?.verdict, tries.len()))
    }

    /// The text for the chat. `system` holds lines such as the system version.
    pub fn result(&self, build: &str, system: &Outcome) -> String {
        let mut lines = vec![format!("Sneck visit, build {build}")];
        lines.push(system.facts().join(", "));
        for test in System::HERE.tests() {
            let name = test.name();
            let Some((last, before)) = self.tries.get(test).and_then(|tries| tries.split_last())
            else {
                lines.push(format!("{name}: {}", Verdict::NotRun));
                continue;
            };
            if before.is_empty() {
                lines.push(format!("{name}: {}", line(last)));
                continue;
            }
            // A pass after a failure must not look like a clean one.
            let count = before.len() + 1;
            lines.push(format!("{name}: try {count} of {count}, {}", line(last)));
            for (number, outcome) in before.iter().enumerate() {
                lines.push(format!("  try {}, {}", number + 1, line(outcome)));
            }
        }
        lines.push(String::new());
        lines.join("\n")
    }
}

fn line(outcome: &Outcome) -> String {
    match outcome.facts() {
        [] => outcome.verdict.to_string(),
        facts => format!("{}. {}", outcome.verdict, facts.join(", ")),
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
        saved.record(Test::Programs, outcome);
        saved.running = Some(Test::Update);
        saved.first_build = Some("0.0.1".to_owned());
        saved.granted = Some(Granted {
            build: "0.0.1".to_owned(),
            accessibility: true,
            automation: None,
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
        saved.record(Test::Programs, outcome);
        let system = Outcome::new(Verdict::Info).with("screens", 2_u32);
        let result = saved.result("0.0.1", &system);
        assert!(result.starts_with("Sneck visit, build 0.0.1\nscreens 2\n"));
        assert!(result.contains("\nBundled programs: FAIL. node no\n"));
        assert_eq!(result.lines().count(), 2 + System::HERE.tests().len());
    }

    #[test]
    fn a_pass_after_a_failure_names_the_failure() {
        let mut saved = Saved::default();
        let failed = Outcome::passed_if(false).with("stopped", "paste did not arrive");
        saved.record(Test::Programs, failed);
        saved.record(Test::Programs, Outcome::passed_if(true).with("node", true));
        assert_eq!(saved.last(Test::Programs), Some((Verdict::Pass, 2)));
        let result = saved.result("0.0.1", &Outcome::new(Verdict::Info));
        let expected = "\nBundled programs: try 2 of 2, pass. node yes\n  try 1, FAIL. stopped paste did not arrive\n";
        // Other tests follow on a Mac and a PC.
        assert!(result.contains(expected), "{result}");
    }

    #[test]
    fn skipping_never_replaces_a_result() {
        let mut saved = Saved::default();
        assert_eq!(saved.last(Test::Lock), None);
        saved.record(Test::Lock, Outcome::new(Verdict::Skipped));
        assert_eq!(saved.last(Test::Lock), Some((Verdict::Skipped, 1)));
        saved.record(Test::Lock, Outcome::passed_if(false));
        saved.record(Test::Lock, Outcome::new(Verdict::Skipped));
        assert_eq!(saved.last(Test::Lock), Some((Verdict::Fail, 1)));
    }
}
