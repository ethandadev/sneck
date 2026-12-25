//! Every operation with all that the catalog says about it, as `operations.txt`
//! lists it.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Serialize;
use sneck_contracts::action::{
    ActionSpec, AiUse, FieldKind, InputField, LauncherWindow, OperationSpec, OutputSpec,
    PermissionNeed, SendsHost,
};
use sneck_contracts::system::PerSystem;

/// The lines of each action, by its number.
static TABLE: LazyLock<BTreeMap<u16, Vec<String>>> = LazyLock::new(|| {
    let mut table = BTreeMap::new();
    let lines = include_str!("operations.txt").lines();
    let (mut number, mut operation) = (0, "");
    for line in lines.filter(|line| !line.starts_with('#') && !line.is_empty()) {
        let text = line.trim_start();
        let start = text.split([' ', ':']).next().unwrap();
        let text = match line.len() - text.len() {
            0 => {
                number = start.parse().unwrap();
                assert!(!table.contains_key(&number), "{number} is there twice");
                text.to_owned()
            }
            2 => {
                operation = start;
                text.to_owned()
            }
            4 => format!("{operation} {text}"),
            other => panic!("{other} spaces in front of \"{text}\""),
        };
        table.entry(number).or_insert_with(Vec::new).push(text);
    }
    table
});

/// Each line that is only in the catalog or only in the table. One that is
/// different is both.
pub fn faults(number: u16, spec: &ActionSpec) -> Vec<String> {
    let listed = TABLE.get(&number).map_or(&[][..], Vec::as_slice);
    let mut found = vec![format!(
        "{number} {}: {}, reaches {}, Enter says {}",
        spec.id,
        word(&spec.view),
        word(&spec.reach),
        words(&spec.enter)
    )];
    found.extend(spec.operations.iter().flat_map(lines));
    let in_catalog = found.iter().filter(|one| !listed.contains(one));
    let in_table = listed.iter().filter(|one| !found.contains(one));
    let mut faults: Vec<String> = in_catalog
        .map(|line| format!("only the catalog has \"{line}\""))
        .chain(in_table.map(|line| format!("only operations.txt has \"{line}\"")))
        .collect();
    if faults.is_empty() && found != listed {
        faults.push("its lines have another order than in operations.txt".to_owned());
    }
    faults
}

/// What it may do, what the AI is told about it, and each input. Without `..`,
/// so a new key has to get its place here before this compiles.
fn lines(operation: &OperationSpec) -> Vec<String> {
    let OperationSpec {
        id,
        title,
        input,
        output: OutputSpec {
            text,
            values,
            secret,
        },
        risk,
        reads,
        sends_to,
        opens,
        permissions,
        ai,
        ai_description,
        timeout_ms: _,
        // `src/registry.rs` looks for the test of a ready one.
        state: _,
        as_you_type,
        launcher,
        unlisted,
    } = operation;

    let mut marks = vec![
        word(risk),
        match ai {
            AiUse::No => "no AI".to_owned(),
            AiUse::Offered => "offered".to_owned(),
            AiUse::AlwaysAsks => "asks".to_owned(),
        },
        format!("{:?}", operation.timeout()),
    ];
    let hides_first = *launcher == LauncherWindow::HidesFirst;
    let others = [
        (*as_you_type, "as you type"),
        (hides_first, "hides first"),
        (*unlisted, "unlisted"),
    ];
    let others = others.iter().filter(|(has_it, _)| *has_it);
    marks.extend(others.map(|(_, mark)| (*mark).to_owned()));
    let title = title
        .as_ref()
        .map_or(String::new(), |title| format!(" {}", words(title)));

    let mut parts = vec![format!("{id}{title}: {}", marks.join(", "))];
    if !reads.is_empty() {
        parts.push(format!("reads {}", list(reads)));
    }
    for place in sends_to {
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
    if !opens.is_empty() {
        parts.push(format!("opens {}", list(opens)));
    }
    if !permissions.is_empty() {
        let need = |need: &PermissionNeed| {
            let mark = if need.optional { "?" } else { "" };
            format!("{}{mark}", word(&need.permission))
        };
        let needs: Vec<_> = permissions.iter().map(need).collect();
        parts.push(format!("needs {}", needs.join(", ")));
    }
    let text = match (text, secret) {
        (false, _) => None,
        (true, false) => Some("text".to_owned()),
        (true, true) => Some("secret text".to_owned()),
    };
    let returns: Vec<_> = text.into_iter().chain(values.iter().map(word)).collect();
    if !returns.is_empty() {
        parts.push(format!("returns {}", returns.join(", ")));
    }

    let mut lines = vec![parts.join(" | ")];
    lines.extend(
        ai_description
            .iter()
            .map(|text| format!("{id} tells the AI \"{text}\"")),
    );
    lines.extend(input.iter().map(|field| format!("{id} {}", takes(field))));
    lines
}

/// Such as `takes minutes "Minutes": integer 1 to 1440 = 10`.
fn takes(field: &InputField) -> String {
    let InputField {
        name,
        label,
        accepts,
        about,
        default,
        optional,
        fill_from,
    } = field;
    let mut kind = match accepts {
        FieldKind::Text { lines, longest } => {
            let kind = if *lines { "lines" } else { "text" };
            format!("{kind} up to {longest}")
        }
        FieldKind::Integer { min, max } => format!("integer {min} to {max}"),
        FieldKind::Decimal => "decimal".to_owned(),
        FieldKind::Flag => "flag".to_owned(),
        FieldKind::Choice { options } => {
            let values: Vec<_> = options.iter().map(|option| &*option.value).collect();
            format!("one of {}", values.join(", "))
        }
        FieldKind::Files { folders, most } => {
            let kind = if *folders {
                "files or folders"
            } else {
                "files"
            };
            format!("{kind} up to {most}")
        }
        FieldKind::Texts { most } => format!("texts up to {most}"),
    };
    if let Some(default) = default {
        kind = format!("{kind} = {}", serde_json::to_string(default).unwrap());
    }
    if *optional {
        kind.push_str(", optional");
    }
    let mut parts = vec![format!("takes {name} \"{label}\": {kind}")];
    if !fill_from.is_empty() {
        parts.push(format!("from {}", list(fill_from)));
    }
    parts.extend(about.iter().map(|hint| format!("hint \"{hint}\"")));
    parts.join(" | ")
}

/// A text that a person reads, on each system.
fn words(text: &PerSystem<String>) -> String {
    match text {
        PerSystem::Same(text) => format!("\"{text}\""),
        PerSystem::Each { macos, windows } => format!("\"{macos}\" or \"{windows}\""),
    }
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
