//! Every operation with what it may do, as `operations.txt` lists them.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Serialize;
use sneck_contracts::action::{
    ActionSpec, AiUse, LauncherWindow, OperationSpec, PermissionNeed, SendsHost,
};
use sneck_contracts::system::PerSystem;

/// The lines of each action, by its number.
static TABLE: LazyLock<BTreeMap<u16, Vec<&str>>> = LazyLock::new(|| {
    let mut table = BTreeMap::new();
    let lines = include_str!("operations.txt").lines();
    let mut number = 0;
    for line in lines.filter(|line| !line.starts_with('#') && !line.is_empty()) {
        if !line.starts_with(' ') {
            let start = line.split(' ').next().unwrap();
            number = start.parse().unwrap();
            assert!(!table.contains_key(&number), "{number} is there twice");
        }
        table
            .entry(number)
            .or_insert_with(Vec::new)
            .push(line.trim());
    }
    table
});

/// Each operation that is only in the catalog or only in the table. One that is
/// different is both.
pub fn faults(number: u16, spec: &ActionSpec) -> Vec<String> {
    let listed = TABLE.get(&number).map_or(&[][..], Vec::as_slice);
    let mut found = vec![format!(
        "{number} {}: {}, reaches {}",
        spec.id,
        word(&spec.view),
        word(&spec.reach)
    )];
    found.extend(spec.operations.iter().map(line));
    let in_catalog = found.iter().filter(|one| !listed.contains(&one.as_str()));
    let in_table = listed
        .iter()
        .filter(|one| !found.iter().any(|found| found == **one));
    let mut faults: Vec<String> = in_catalog
        .map(|line| format!("only the catalog has \"{line}\""))
        .chain(in_table.map(|line| format!("only operations.txt has \"{line}\"")))
        .collect();
    if faults.is_empty() && !found.iter().eq(listed) {
        faults.push("its operations have another order than in operations.txt".to_owned());
    }
    faults
}

/// The line of an operation. `clipboard?` is a permission that it can do without.
fn line(operation: &OperationSpec) -> String {
    let title = match &operation.title {
        None => String::new(),
        Some(PerSystem::Same(title)) => format!(" \"{title}\""),
        Some(PerSystem::Each { macos, windows }) => format!(" \"{macos}\" or \"{windows}\""),
    };
    let mut words = vec![word(&operation.risk)];
    words.push(match operation.ai {
        AiUse::No => "no AI".to_owned(),
        AiUse::Offered => "offered".to_owned(),
        AiUse::AlwaysAsks => "asks".to_owned(),
    });
    let marks = [
        (operation.as_you_type, "as you type"),
        (
            operation.launcher == LauncherWindow::HidesFirst,
            "hides first",
        ),
        (operation.unlisted, "unlisted"),
    ];
    let marks = marks.iter().filter(|(has_it, _)| *has_it);
    words.extend(marks.map(|(_, mark)| (*mark).to_owned()));

    let mut parts = vec![format!("{}{title}: {}", operation.id, words.join(", "))];
    for field in operation
        .input
        .iter()
        .filter(|field| !field.fill_from.is_empty())
    {
        parts.push(format!(
            "fills {} from {}",
            field.name,
            list(&field.fill_from)
        ));
    }
    if !operation.reads.is_empty() {
        parts.push(format!("reads {}", list(&operation.reads)));
    }
    for place in &operation.sends_to {
        let inputs = match place.inputs.is_empty() {
            true => "nothing typed".to_owned(),
            false => list(&place.inputs),
        };
        let host = match &place.host {
            SendsHost::Named(host) => host.to_string(),
            SendsHost::OfInput(link) => format!("the host in {}", link.of_input),
        };
        parts.push(format!("sends {inputs} to {host}"));
    }
    if !operation.opens.is_empty() {
        parts.push(format!("opens {}", list(&operation.opens)));
    }
    if !operation.permissions.is_empty() {
        let need = |need: &PermissionNeed| {
            let mark = if need.optional { "?" } else { "" };
            format!("{}{mark}", word(&need.permission))
        };
        let needs: Vec<_> = operation.permissions.iter().map(need).collect();
        parts.push(format!("needs {}", needs.join(", ")));
    }
    let output = &operation.output;
    let text = match (output.text, output.secret) {
        (false, _) => None,
        (true, false) => Some("text".to_owned()),
        (true, true) => Some("secret text".to_owned()),
    };
    let returns: Vec<_> = text
        .into_iter()
        .chain(output.values.iter().map(word))
        .collect();
    if !returns.is_empty() {
        parts.push(format!("returns {}", returns.join(", ")));
    }
    parts.join(" | ")
}

fn list<T: Serialize>(items: &[T]) -> String {
    let words: Vec<_> = items.iter().map(word).collect();
    words.join(", ")
}

/// How the catalog writes it.
fn word<T: Serialize>(item: &T) -> String {
    match serde_json::to_value(item) {
        Ok(serde_json::Value::String(word)) => word,
        other => panic!("{other:?} is not one word"),
    }
}
