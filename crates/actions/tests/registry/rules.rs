//! The rules. Each one returns what is wrong, as sentences for the author.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use sneck_contracts::action::{
    ActionHandlers, ActionKind, ActionSpec, AiUse, FieldKind, FillFrom, Group, OperationSpec,
    Reach, ReadSource, Risk, SendsHost, State,
};
use sneck_contracts::system::{PerSystem, Permission, System};

use crate::words;

/// Everything that the rules look at. A test changes one thing in it.
pub struct Registry {
    pub specs: Vec<ActionSpec>,
    pub handlers: Vec<ActionHandlers>,
    /// `spec/001-change-case.json` and the others, by their number.
    pub plans: BTreeMap<u16, Plan>,
    /// Every file in `src`, by its path from there with `/` between folders.
    pub sources: BTreeMap<String, String>,
}

/// What a file in `spec/` says that the catalog says too, and when it is due.
#[derive(Debug, Clone, Deserialize)]
pub struct Plan {
    pub number: u16,
    pub id: String,
    pub kind: ActionKind,
    pub group: Group,
    pub milestone: Milestone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Milestone {
    #[serde(rename = "1")]
    First,
    #[serde(rename = "2a")]
    SecondA,
    #[serde(rename = "2b")]
    SecondB,
    #[serde(rename = "2c")]
    SecondC,
}

type Table = &'static [(u16, &'static [&'static str])];

/// Cannot be undone, or can lose work.
const DESTROY: Table = &[
    (24, &["stop", "force-stop"]),
    (31, &["restart", "shut-down", "log-out"]),
    (33, &["empty"]),
    (35, &["force-quit"]),
    (36, &["quit-all"]),
    (40, &["restart"]),
];

/// Every other operation that alters something, apart from the ones that undo.
/// 9 and 66 open a link in the browser. 74 notes the last picks of a saved list.
const CHANGE: Table = &[
    (6, &["paste"]),
    (9, &["open"]),
    (12, &["save"]),
    (26, &["start", "stop"]),
    (27, &["lock"]),
    (28, &["sleep"]),
    (29, &["switch"]),
    (30, &["set", "mute", "unmute"]),
    (32, &["switch", "mute", "unmute"]),
    (34, &["eject", "eject-all"]),
    (35, &["quit"]),
    (41, &["create"]),
    (42, &["clean"]),
    (43, &["rename"]),
    (44, &["compress"]),
    (45, &["resize"]),
    (46, &["convert"]),
    (47, &["merge"]),
    (49, &["remove"]),
    (50, &["open"]),
    (51, &["start", "stop"]),
    (52, &["start", "lap", "stop", "reset"]),
    (53, &["start", "pause", "resume", "end"]),
    (54, &["set", "remove"]),
    (57, &["add", "check-off", "edit", "remove"]),
    (58, &["add"]),
    (
        59,
        &["start", "stop", "count-interruption", "export", "settle"],
    ),
    (65, &["save"]),
    (66, &["open"]),
    (74, &["pick-saved", "save-list", "delete-list"]),
    (76, &["water"]),
];

const NOT_OFFERED: &[u16] = &[67, 68, 75, 76, 77, 78, 79, 82, 88, 89, 96, 98];

/// They ask each time, even if the person relaxed the rule for reading. An empty
/// list means every operation.
const ALWAYS_ASKS: Table = &[
    (7, &[]),
    (14, &[]),
    (16, &["hash-file"]),
    (24, &[]),
    (37, &[]),
    (38, &[]),
    (39, &[]),
    (48, &[]),
    (49, &[]),
    (54, &[]),
    (57, &[]),
    (59, &[]),
    (62, &[]),
    (64, &[]),
    (66, &[]),
    (70, &[]),
    (94, &["beep"]),
    (97, &[]),
    (99, &[]),
];

const HOSTS: Table = &[
    (62, &["www.ecb.europa.eu"]),
    (70, &["api.open-meteo.com", "geocoding-api.open-meteo.com"]),
];

/// They open a link that they found, wherever it leads.
const OPEN_A_LINK: &[u16] = &[9, 66];

const FUNNY_WITH_THE_SELECTION: &[u16] = &[83, 91, 92, 93, 94, 95];
const WITH_CREDITS: &[u16] = &[23, 55, 62, 65, 66, 69, 70, 92];
const TITLES_FOR_EACH_SYSTEM: &[u16] = &[33, 40];

/// Parts of an action that come later than the rest of it.
const LATER: Table = &[(16, &["hash-file"]), (94, &["beep"])];

/// A handler reaches the system only through its `Context`, which refuses what
/// goes beyond the catalog. These would go past it. `cfg` would hide the code of
/// one system from the tests on the other.
const PAST_THE_GUARD: &str = concat!(
    r"std::(fs|process)\b|std::\{[^;]*\b(fs|process)\b|sneck_platform|\bunsafe\b",
    r"|\bTcp(Stream|Listener)\b|\bUdpSocket\b|\bcfg!?\((windows|unix|target_|not\()",
);

fn is_in(table: Table, number: u16, operation: &str) -> bool {
    let mut rows = table.iter();
    rows.any(|(row, ids)| *row == number && (ids.is_empty() || ids.contains(&operation)))
}

fn crate_folder() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn files(folder: &Path, ending: &str) -> Vec<(PathBuf, String)> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    let mut paths: Vec<_> = paths
        .filter(|path| path.extension().is_some_and(|found| found == ending))
        .collect();
    paths.sort();
    let read = |path: PathBuf| {
        let text = fs::read_to_string(&path).unwrap();
        (path, text)
    };
    paths.into_iter().map(read).collect()
}

/// The names of the tests in a file. One that is ignored does not count.
fn tests_in(source: &str) -> Vec<String> {
    static TEST: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^\s*#\[test\]\s*fn (\w+)\(").unwrap());
    let names = TEST.captures_iter(source);
    names.map(|found| found[1].to_owned()).collect()
}

impl Registry {
    pub fn real() -> Self {
        static SPECS: LazyLock<Vec<ActionSpec>> = LazyLock::new(|| {
            let text = fs::read_to_string(crate_folder().join("catalog.toml")).unwrap();
            sneck_actions::catalog(&text).unwrap()
        });
        static PLANS: LazyLock<BTreeMap<u16, Plan>> = LazyLock::new(|| {
            let plans =
                files(&crate_folder().join("spec"), "json")
                    .into_iter()
                    .map(|(path, text)| {
                        let plan: Plan = serde_json::from_str(&text).unwrap();
                        let name = format!("{:03}-{}.json", plan.number, plan.id);
                        assert!(path.ends_with(name), "{} has another name", path.display());
                        (plan.number, plan)
                    });
            plans.collect()
        });
        static SOURCES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
            let root = crate_folder().join("src");
            let mut sources = BTreeMap::new();
            let mut folders = vec![root.clone()];
            while let Some(folder) = folders.pop() {
                for (path, text) in files(&folder, "rs") {
                    let name = path.strip_prefix(&root).unwrap().to_str().unwrap();
                    sources.insert(name.replace('\\', "/"), text);
                }
                let inside = fs::read_dir(&folder).unwrap();
                let paths = inside.map(|entry| entry.unwrap().path());
                folders.extend(paths.filter(|path| path.is_dir()));
            }
            sources
        });
        Self {
            specs: SPECS.clone(),
            handlers: sneck_actions::handlers(),
            plans: PLANS.clone(),
            sources: SOURCES.clone(),
        }
    }

    pub fn action(&mut self, number: u16) -> &mut ActionSpec {
        let mut specs = self.specs.iter_mut();
        specs.find(|spec| spec.number == Some(number)).unwrap()
    }

    pub fn faults(&self) -> Vec<String> {
        let mut faults = self.numbers();
        faults.extend(self.names());
        faults.extend(self.milestones());
        faults.extend(self.past_the_guard());
        for spec in &self.specs {
            let number = spec.number.unwrap_or_default();
            let found = [
                spec.faults(),
                self.plan(number, spec),
                self.code(number, spec),
                copy(spec),
                system_titles(number, spec),
                keywords(spec),
                risks(number, spec),
                network(number, spec),
                ai(number, spec),
                inputs(number, spec),
                permissions(spec),
                rest(number, spec),
            ];
            let name = format!("{number} {}", spec.id);
            faults.extend(found.concat().iter().map(|text| format!("{name}: {text}")));
        }
        faults
    }

    fn numbers(&self) -> Vec<String> {
        let mut faults = Vec::new();
        if self.specs.len() != 100 {
            faults.push(format!("the catalog has {} actions", self.specs.len()));
        }
        for (place, spec) in self.specs.iter().enumerate() {
            let expected = u16::try_from(place + 1).ok();
            if spec.number != expected {
                faults.push(format!("{} is not at the place of its number", spec.id));
            }
        }
        for (kind, expected) in [(ActionKind::Useful, 70), (ActionKind::Funny, 30)] {
            let count = self.specs.iter().filter(|spec| spec.kind == kind).count();
            if count != expected {
                faults.push(format!("{count} actions are {kind:?}"));
            }
        }
        faults
    }

    fn names(&self) -> Vec<String> {
        let mut faults = Vec::new();
        let mut names = BTreeSet::new();
        for spec in &self.specs {
            if !names.insert(("id", spec.id.to_string())) {
                faults.push(format!("two actions have the id {}", spec.id));
            }
            for (system, name) in [(System::Macos, "macOS"), (System::Windows, "Windows")] {
                let title = spec.title.on(system).to_lowercase();
                if !names.insert((name, title.clone())) {
                    faults.push(format!("two actions are called {title} on {name}"));
                }
            }
        }
        faults
    }

    fn milestones(&self) -> Vec<String> {
        use Milestone::{First, SecondA, SecondB, SecondC};
        let expected = [(First, 58), (SecondA, 9), (SecondB, 17), (SecondC, 16)];
        let count = |due| {
            self.plans
                .values()
                .filter(|plan| plan.milestone == due)
                .count()
        };
        let counts = expected.map(|(due, expected)| (due, count(due), expected));
        let wrong = counts
            .iter()
            .filter(|(_, count, expected)| count != expected);
        wrong
            .map(|(due, count, _)| format!("{count} actions are due in milestone {due:?}"))
            .collect()
    }

    fn plan(&self, number: u16, spec: &ActionSpec) -> Vec<String> {
        match self.plans.get(&number) {
            None => vec!["it has no file in spec/".to_owned()],
            Some(plan)
                if (&*plan.id, plan.kind, plan.group)
                    != (spec.id.as_str(), spec.kind, spec.group) =>
            {
                vec!["its file in spec/ has another id, kind or group".to_owned()]
            }
            Some(_) => Vec::new(),
        }
    }

    /// In every file of the crate, apart from modules that are only there in
    /// tests.
    fn past_the_guard(&self) -> Vec<String> {
        static PAST: LazyLock<Regex> = LazyLock::new(|| Regex::new(PAST_THE_GUARD).unwrap());
        static IN_TESTS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"#\[cfg\(test\)\]\s*mod (\w+);").unwrap());
        let sources = self.sources.values();
        let in_tests: BTreeSet<_> = sources
            .flat_map(|source| IN_TESTS.captures_iter(source))
            .map(|found| format!("{}.rs", &found[1]))
            .collect();
        let mut faults = Vec::new();
        for (path, source) in &self.sources {
            let name = path.rsplit('/').next().unwrap_or_default();
            if let Some(found) = PAST.find(source).filter(|_| !in_tests.contains(name)) {
                let found = found.as_str();
                faults.push(format!("{path} goes past the guard with {found}"));
            }
        }
        faults
    }

    /// Its handlers work on both systems, because they ask the platform and not
    /// the compiler which one it is. A test belongs to the operation whose id its
    /// name starts with, such as `hash_file_reads_in_pieces` to `hash-file`.
    fn code(&self, number: u16, spec: &ActionSpec) -> Vec<String> {
        let mut faults = Vec::new();
        match self.handlers.iter().find(|one| one.action == spec.id) {
            Some(handlers) => faults.extend(handlers.faults(spec)),
            None => faults.push("nothing returns its handlers".to_owned()),
        }
        let snake = |id: &str| id.replace('-', "_");
        let file = format!("a{number:03}_{}.rs", snake(spec.id.as_str()));
        let Some(source) = self.sources.get(&file) else {
            faults.push(format!("there is no src/{file}"));
            return faults;
        };

        let tests = tests_in(source);
        let owner = |test: &String| {
            let ids = spec
                .operations
                .iter()
                .map(|operation| operation.id.as_str());
            let fits = |id: &&str| format!("{test}_").starts_with(&format!("{}_", snake(id)));
            ids.filter(fits).max_by_key(|id| id.len())
        };
        let tested: BTreeSet<_> = tests.iter().filter_map(owner).collect();
        for operation in &spec.operations {
            let id = operation.id.as_str();
            if operation.state == State::Ready && !tested.contains(id) {
                let name = snake(id);
                faults.push(format!(
                    "{id} is ready but no test in {file} starts with {name}"
                ));
            }
        }
        let has_both = System::ALL
            .iter()
            .all(|system| spec.platforms.contains(system));
        if !has_both {
            faults.push("it does not run on both systems".to_owned());
        }
        faults
    }

    /// Every operation that has to be ready for this milestone and is not.
    pub fn missing(&self, milestone: Milestone) -> Vec<String> {
        let mut missing = Vec::new();
        for spec in &self.specs {
            let number = spec.number.unwrap_or_default();
            for operation in &spec.operations {
                let due = match is_in(LATER, number, operation.id.as_str()) {
                    true => Milestone::SecondC,
                    false => self.plans[&number].milestone,
                };
                if due <= milestone && operation.state != State::Ready {
                    missing.push(format!("{}: {}", spec.id, operation.id));
                }
            }
        }
        missing
    }
}

/// Each system uses its own word for the same thing.
fn system_titles(number: u16, spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    let has_two = matches!(spec.title, PerSystem::Each { .. });
    if has_two != TITLES_FOR_EACH_SYSTEM.contains(&number) {
        faults.push("only 33 and 40 have a title for each system".to_owned());
    }
    let operations = spec.operations.iter().filter_map(|one| one.title.as_ref());
    for title in operations.chain([&spec.title]) {
        let foreign = [
            (System::Macos, ["Recycle Bin", "File Explorer"]),
            (System::Windows, ["Trash", "Finder"]),
        ];
        for (system, names) in foreign {
            let title = title.on(system);
            if names.iter().any(|name| title.contains(name)) {
                faults.push(format!("{title} has the word of another system"));
            }
        }
    }
    faults
}

fn copy(spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    let entry = serde_json::to_value(spec).unwrap();
    for (path, text) in words::texts(&entry) {
        let wrong = words::faults(text).into_iter();
        faults.extend(wrong.map(|fault| format!("{path} {fault}")));
    }
    for (place, operation) in spec.operations.iter().enumerate() {
        let id = &operation.id;
        match &operation.title {
            None if place > 0 => faults.push(format!("{id} needs a title for its button")),
            None => {}
            Some(title) => {
                let is_long = |system: &System| title.on(*system).chars().count() > 32;
                if System::ALL.iter().any(is_long) {
                    faults.push(format!("the title of {id} is over 32 characters"));
                }
            }
        }
        let description = operation.ai_description.as_deref().unwrap_or_default();
        if description.chars().count() > 80 {
            faults.push(format!("the AI description of {id} is over 80 characters"));
        }
    }
    faults
}

/// Search looks through the title anyway, so a keyword adds a word that is not
/// there.
fn keywords(spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    if spec.keywords.len() < 3 {
        faults.push("it has fewer than three keywords".to_owned());
    }
    let mut seen = BTreeSet::new();
    for keyword in &spec.keywords {
        if !seen.insert(keyword) {
            faults.push(format!("the keyword {keyword} is there twice"));
        }
        if keyword.trim() != keyword || keyword.to_lowercase() != *keyword {
            faults.push(format!(
                "the keyword {keyword} has capitals or spaces around it"
            ));
        }
        let is_there = |system: &System| spec.title.on(*system).to_lowercase().contains(keyword);
        if System::ALL.iter().all(is_there) {
            faults.push(format!("the keyword {keyword} is in the title"));
        }
    }
    faults
}

fn is_undo(operation: &OperationSpec) -> bool {
    operation.id.as_str().starts_with("undo-")
}

/// A handler that changes something under risk `read` is stopped by the guard,
/// which `reads` shows. This is for an entry that has the wrong risk.
fn risks(number: u16, spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    for operation in &spec.operations {
        let id = operation.id.as_str();
        let expected = match () {
            () if is_in(DESTROY, number, id) => Risk::Destroy,
            () if is_in(CHANGE, number, id) || is_undo(operation) => Risk::Change,
            () => Risk::Read,
        };
        if operation.risk != expected {
            let risk = operation.risk;
            faults.push(format!("{id} is {risk:?} but has to be {expected:?}"));
        }
        if is_undo(operation) && !operation.unlisted {
            faults.push(format!("{id} is listed, but only an undo starts it"));
        }
    }
    if spec.undo != spec.operations.iter().any(is_undo) {
        faults.push("undo does not say whether it has an operation that undoes".to_owned());
    }
    faults
}

fn network(number: u16, spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    let mut hosts = BTreeSet::new();
    for operation in &spec.operations {
        for place in &operation.sends_to {
            match &place.host {
                SendsHost::Named(host) => _ = hosts.insert(host.to_string()),
                SendsHost::OfInput(_) if OPEN_A_LINK.contains(&number) => {}
                SendsHost::OfInput(_) => faults.push(format!("{} opens a link", operation.id)),
            }
        }
        if !operation.opens.is_empty() {
            faults.push(format!("{} opens another app with a link", operation.id));
        }
    }
    let row = HOSTS.iter().find(|(row, _)| *row == number);
    let expected = row.map_or(&[][..], |(_, hosts)| hosts);
    if !hosts
        .iter()
        .map(String::as_str)
        .eq(expected.iter().copied())
    {
        faults.push(format!("it contacts {hosts:?} and not {expected:?}"));
    }
    faults
}

fn ai(number: u16, spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    let is_offered = spec.operations.iter().any(|one| one.ai != AiUse::No);
    if is_offered == NOT_OFFERED.contains(&number) {
        let is = if is_offered { "is" } else { "is not" };
        faults.push(format!("it {is} offered to the AI"));
    }
    for operation in &spec.operations {
        let asks = operation.risk != Risk::Read
            || !operation.sends_to.is_empty()
            || is_in(ALWAYS_ASKS, number, operation.id.as_str());
        let expected = match asks {
            true => AiUse::AlwaysAsks,
            false => AiUse::Offered,
        };
        if operation.ai != AiUse::No && operation.ai != expected {
            let (id, ai) = (&operation.id, operation.ai);
            faults.push(format!("the AI use of {id} is {ai:?} and not {expected:?}"));
        }
    }
    faults
}

fn inputs(number: u16, spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    let is_shy = spec.kind == ActionKind::Funny && !FUNNY_WITH_THE_SELECTION.contains(&number);
    for operation in &spec.operations {
        let fills = operation
            .input
            .iter()
            .any(|field| !field.fill_from.is_empty());
        let looks = [ReadSource::Selection, ReadSource::Clipboard]
            .iter()
            .any(|source| operation.reads.contains(source));
        if is_shy && (fills || looks) {
            faults.push(format!(
                "{} takes the selection or the clipboard",
                operation.id
            ));
        }
    }
    faults
}

/// Every Paste button needs Accessibility, and so does reading the selection.
fn permissions(spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    for operation in &spec.operations {
        let fills = |sources: &[FillFrom]| {
            let mut all = operation.input.iter().flat_map(|field| &field.fill_from);
            all.any(|source| sources.contains(source))
        };
        let reads = |source| operation.reads.contains(&source);
        let takes_files = operation
            .input
            .iter()
            .any(|field| matches!(field.accepts, FieldKind::Files { .. }));
        let needs = [
            (
                Permission::Accessibility,
                operation.output.text || fills(&[FillFrom::Selection]),
            ),
            (
                Permission::Clipboard,
                reads(ReadSource::Clipboard) || fills(&[FillFrom::Clipboard]),
            ),
            (
                Permission::AutomationFinder,
                fills(&[FillFrom::SelectedFiles, FillFrom::FrontFolder]),
            ),
            (
                Permission::FilesAndFolders,
                takes_files || reads(ReadSource::Files),
            ),
            (Permission::ScreenRecording, reads(ReadSource::Screen)),
        ];
        for (permission, is_needed) in needs {
            let mut listed = operation.permissions.iter();
            if is_needed && !listed.any(|need| need.permission == permission) {
                faults.push(format!("{} needs {permission:?}", operation.id));
            }
        }
    }
    faults
}

fn rest(number: u16, spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    if spec.credits.is_empty() == WITH_CREDITS.contains(&number) {
        faults.push("only the actions with outside sources have credits, and all of them".into());
    }
    if (spec.reach == Reach::None) != (number == 100) {
        faults.push("only action 100 reaches nothing".to_owned());
    }
    let has_secret = spec.operations.iter().any(|one| one.output.secret);
    if has_secret != (number == 69) {
        faults.push("only the password of action 69 is secret".to_owned());
    }
    faults
}
