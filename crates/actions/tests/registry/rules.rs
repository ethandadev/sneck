//! The rules. Each one returns what is wrong, as sentences for the author.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use sneck_contracts::action::{
    ActionHandlers, ActionKind, ActionSpec, AiUse, Choice, FieldKind, FillFrom, Group,
    OperationSpec, ReadSource, Risk, State, ViewKind,
};
use sneck_contracts::system::{PerSystem, Permission, System};
use sneck_contracts::value::Value;

use crate::{operations, searches, words};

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
    pub title: String,
    pub does: String,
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

/// 33 and 40 name the thing itself, which each system calls by another name.
/// Every other title is the one in `spec/`.
const TITLES_FOR_EACH_SYSTEM: &[(u16, &str, &str)] = &[
    (33, "Empty the Trash", "Empty the Recycle Bin"),
    (40, "Restart Finder", "Restart File Explorer"),
];

/// They show something while the person types, and Enter fetches what is newer.
const SENDS_ON_ENTER: &[u16] = &[62];

const FUNNY_WITH_THE_SELECTION: &[u16] = &[83, 91, 92, 93, 94, 95];

/// What the credits have to name.
const CREDITS: &[(u16, &[&str])] = &[
    (23, &["IANA"]),
    (55, &["GeoNames", "CC BY 4.0"]),
    (62, &["European Central Bank"]),
    (65, &["DENSO WAVE"]),
    (66, &["DENSO WAVE"]),
    (69, &["Electronic Frontier Foundation", "Attribution 4.0"]),
    (70, &["Open-Meteo.com", "CC BY 4.0", "GeoNames"]),
    (92, &["Unicode"]),
];

/// Operations that come later than the rest of their action.
const LATER: &[(u16, &str)] = &[(16, "hash-file"), (94, "beep")];

/// Titles that say it in other words than the value.
const CHOICES: &[(&str, &str)] = &[
    ("two-spaces", "2 spaces"),
    ("four-spaces", "4 spaces"),
    ("as-is", "As they are"),
    ("crlf", "CR LF"),
    ("2", "Binary"),
    ("8", "Octal"),
    ("10", "Decimal"),
    ("16", "Hexadecimal"),
    ("toggle", "Switch"),
    ("celsius", "°C"),
    ("fahrenheit", "°F"),
];

/// `clippy.toml` refuses what goes past the `Context` of a handler. It cannot
/// see code that is left out of one build, such as that of another system, or of
/// a release. So every file is the same in each build, apart from its tests. It
/// has no lint for a constant either, and some of them tell which system it is.
/// And it sees only `str::parse` where a text becomes a `ZonedDateTime`, for
/// which jiff reads the time zone files of the system. This finds the usual ways
/// to write that, but not one where the type is named further away.
const NOT_SEEN_BY_CLIPPY: &str = r"(?x)
    \bcfg\w* | \#!?\[\s*path\b | \binclude\s*! | \bconsts\b | \bMAIN_SEPARATOR\w*
    | \bparse::<[^()]*\bZonedDateTime\b
    | \bZonedDateTime\b[^;{}]*\b(parse\(\)|from_str\b)";

/// What the scan leaves out: a module of tests, and the numbers pi and e.
const FINE: &str = r"#\[cfg\(test\)\]\s*(pub(\(\w+\))?\s+)?mod\s|\bf(32|64)::consts\b";

/// In lib.rs. After a `forbid`, an `allow` further down does not compile.
const FORBIDS: &str = "#![cfg_attr(
    not(test),
    forbid(clippy::disallowed_methods, clippy::disallowed_types)
)]
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]
";

/// `docs/design/action-rules.md` and `docs/plan.md` name them.
fn due(number: u16) -> Milestone {
    match number {
        6 | 7 | 51..=54 | 59 | 62 | 70 => Milestone::SecondA,
        24 | 26..=40 | 64 => Milestone::SecondB,
        41..=50 | 66..=68 | 97..=99 => Milestone::SecondC,
        _ => Milestone::First,
    }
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
        faults.extend(self.past_the_guard());
        faults.extend(searches::missed(&self.specs));
        for spec in &self.specs {
            let number = spec.number.unwrap_or_default();
            let found = [
                spec.faults(),
                self.plan(number, spec),
                self.code(number, spec),
                operations::faults(number, spec),
                copy(spec),
                choices(spec),
                keywords(spec),
                undo(spec),
                ai(spec),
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

    /// The file in `spec/` says what a person reads and when it is due.
    fn plan(&self, number: u16, spec: &ActionSpec) -> Vec<String> {
        let Some(plan) = self.plans.get(&number) else {
            return vec!["it has no file in spec/".to_owned()];
        };
        let mut faults = Vec::new();
        let ids = (&*plan.id, plan.kind, plan.group);
        if ids != (spec.id.as_str(), spec.kind, spec.group) {
            faults.push("its file in spec/ has another id, kind or group".to_owned());
        }
        let mut titles = TITLES_FOR_EACH_SYSTEM.iter();
        let title = match titles.find(|(row, ..)| *row == number) {
            None => PerSystem::Same(plan.title.clone()),
            Some((_, macos, windows)) => PerSystem::Each {
                macos: (*macos).to_owned(),
                windows: (*windows).to_owned(),
            },
        };
        if spec.title != title {
            faults.push(format!("its title is not {title:?}"));
        }
        if spec.does != PerSystem::Same(plan.does.clone()) {
            faults.push("its file in spec/ describes it in other words".to_owned());
        }
        if plan.milestone != due(number) {
            faults.push(format!("it is due in milestone {:?}", due(number)));
        }
        faults
    }

    fn past_the_guard(&self) -> Vec<String> {
        static FOUND: LazyLock<Regex> = LazyLock::new(|| Regex::new(NOT_SEEN_BY_CLIPPY).unwrap());
        static LEFT_OUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(FINE).unwrap());
        let mut faults = Vec::new();
        for (path, source) in &self.sources {
            let mut source = source.clone();
            if path == "lib.rs" {
                let without = source.replacen(FORBIDS, "", 1);
                if without == source {
                    faults.push("lib.rs does not forbid what clippy.toml refuses".to_owned());
                }
                source = without;
            }
            if let Some(found) = FOUND.find(&LEFT_OUT.replace_all(&source, "")) {
                let found = found.as_str();
                faults.push(format!("{path} hides code from the checks with {found}"));
            }
        }
        faults
    }

    /// Its handlers work on both systems, because they ask the platform and not
    /// the compiler which one it is. `src/registry.rs` looks for the tests.
    fn code(&self, number: u16, spec: &ActionSpec) -> Vec<String> {
        let mut faults = Vec::new();
        match self.handlers.iter().find(|one| one.action == spec.id) {
            Some(handlers) => faults.extend(handlers.faults(spec)),
            None => faults.push("nothing returns its handlers".to_owned()),
        }
        let file = format!("a{number:03}_{}.rs", spec.id.as_str().replace('-', "_"));
        if !self.sources.contains_key(&file) {
            faults.push(format!("there is no src/{file}"));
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
                let due = match LATER.contains(&(number, operation.id.as_str())) {
                    true => Milestone::SecondC,
                    false => due(number),
                };
                if due <= milestone && operation.state != State::Ready {
                    missing.push(format!("{}: {}", spec.id, operation.id));
                }
            }
        }
        missing
    }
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
        let mut before = spec.operations[..place].iter();
        if let Some(title) = &operation.title
            && before.any(|other| other.title.as_ref() == Some(title))
        {
            faults.push(format!("another button has the words of {id}"));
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

/// A person picks the title and the action gets the value.
fn choices(spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    for operation in &spec.operations {
        for field in &operation.input {
            let FieldKind::Choice { options } = &field.accepts else {
                continue;
            };
            let mut titles = BTreeSet::new();
            for Choice { value, title } in options {
                let place = format!("{}/{}", operation.id, field.name);
                let plain = title.to_lowercase().replace(' ', "-");
                if !plain.contains(value) && !CHOICES.contains(&(value, title)) {
                    faults.push(format!("{place} calls {value} {title}"));
                }
                if !titles.insert(title) {
                    faults.push(format!("{place} has two choices called {title}"));
                }
            }
        }
    }
    faults
}

fn undo(spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    let is_undo = |operation: &OperationSpec| operation.id.as_str().starts_with("undo-");
    for operation in spec.operations.iter().filter(|one| is_undo(one)) {
        if !operation.unlisted {
            let id = &operation.id;
            faults.push(format!("{id} is listed, but only an undo starts it"));
        }
    }
    if spec.undo != spec.operations.iter().any(is_undo) {
        faults.push("undo does not say whether it has an operation that undoes".to_owned());
    }
    faults
}

/// `operations.txt` says which ones look at something private and ask because of
/// that.
fn ai(spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    for operation in &spec.operations {
        let only_looks = operation.risk == Risk::Read && operation.sends_to.is_empty();
        if operation.ai == AiUse::Offered && !only_looks {
            faults.push(format!(
                "a relaxed rule for reading covers {}",
                operation.id
            ));
        }
    }
    faults
}

fn inputs(number: u16, spec: &ActionSpec) -> Vec<String> {
    let mut faults = Vec::new();
    let is_funny = spec.kind == ActionKind::Funny;
    let is_shy = is_funny && !FUNNY_WITH_THE_SELECTION.contains(&number);
    for operation in &spec.operations {
        let id = &operation.id;
        let fine = [ReadSource::Saved, ReadSource::Computer];
        let looks = operation.reads.iter().any(|source| !fine.contains(source));
        let fills = operation
            .input
            .iter()
            .any(|field| !field.fill_from.is_empty());
        if (is_funny && looks) || (is_shy && fills) {
            faults.push(format!("{id} is a joke and looks at something private"));
        }
        let sends = !operation.sends_to.is_empty();
        if operation.as_you_type && sends && !SENDS_ON_ENTER.contains(&number) {
            faults.push(format!("{id} sends something and runs while you type"));
        }
        let mut fields = operation.input.iter();
        if fields.any(|field| matches!(field.fill_from[..], [FillFrom::Clipboard, _, ..])) {
            faults.push(format!("{id} takes the clipboard before the selection"));
        }
    }
    // Only a form has fields, and Enter runs the first operation.
    let first = &spec.operations[0];
    let mut fields = first.input.iter();
    let needs =
        fields.find(|one| !one.optional && one.default.is_none() && one.fill_from.is_empty());
    if let Some(field) = needs.filter(|_| spec.view != ViewKind::Form) {
        faults.push(format!("nobody can type {} for {}", field.name, first.id));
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
    let sources = CREDITS.iter().find(|(row, _)| *row == number);
    let sources = sources.map_or(&[][..], |(_, sources)| sources);
    if spec.credits.is_empty() != sources.is_empty() {
        faults.push("only the actions with outside sources have credits, and all of them".into());
    }
    let credits = spec.credits.join(" ");
    for source in sources.iter().filter(|source| !credits.contains(**source)) {
        faults.push(format!("the credits do not name {source}"));
    }
    for operation in &spec.operations {
        if operation.timeout_ms < 1000 {
            faults.push(format!("{} has less than a second", operation.id));
        }
    }
    if number == 69 {
        let lowest = [("length", 16), ("words", 6)];
        for (name, lowest) in lowest {
            let mut fields = spec.operations[0].input.iter();
            let field = fields.find(|field| field.name.as_str() == name);
            let is_enough = |value| matches!(value, Value::Integer(number) if number >= lowest);
            if !field
                .and_then(|field| field.default.clone())
                .is_some_and(is_enough)
            {
                faults.push(format!("a usual password has less than {lowest} {name}"));
            }
        }
    }
    faults
}
