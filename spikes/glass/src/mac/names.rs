//! All names of symbols that this Mac knows. The names only, never a drawing.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::Problem;
use super::symbols::{self, Wish};

/// Here macOS itself keeps the lists. Nothing documents the place.
const LISTS: &str = "/System/Library/CoreServices/CoreGlyphs.bundle/Contents/Resources";

/// A property list or a list of texts, as JSON.
fn list(name: &str) -> Option<Value> {
    let done = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(Path::new(LISTS).join(name))
        .output()
        .ok()?;
    serde_json::from_slice(&done.stdout).ok()
}

/// One line for each name: the name, the year and the macOS that brought it,
/// whether AppKit finds it now, and what Apple says about its use.
pub fn write(file: &Path) -> Result<Vec<String>, Problem> {
    let known = list("name_availability.plist").ok_or("macOS keeps its list elsewhere")?;
    let names = known["symbols"]
        .as_object()
        .ok_or("the list has another form")?;
    // Older ones have this text in one folder for each language.
    let limits = [
        "symbol_restrictions.strings",
        "en.lproj/symbol_restrictions.strings",
    ]
    .into_iter()
    .find_map(list)
    .unwrap_or_default();
    let sorted: BTreeMap<_, _> = names.iter().collect();
    let mut lines = vec!["name\tyear\tmacOS\tfound\tuse\n".to_owned()];
    let mut found = Vec::new();
    for (name, year) in sorted {
        let year = year.as_str().unwrap_or_default();
        let system = known["year_to_release"][year]["macOS"]
            .as_str()
            .unwrap_or_default();
        let there = symbols::find(&Wish::new(name, 13.0, 400.0, "medium", 2.0)).is_some();
        let limit = limits[name.as_str()]
            .as_str()
            .unwrap_or_default()
            .replace(['\t', '\n'], " ");
        lines.push(format!("{name}\t{year}\t{system}\t{there}\t{limit}\n"));
        if there {
            found.push(name.clone());
        }
    }
    fs::write(file, lines.concat())?;
    Ok(found)
}
