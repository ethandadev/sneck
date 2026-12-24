use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::capability::is_local_path;
use crate::names::FieldName;
use crate::problem::Problem;
use crate::value::Value;

/// One input of an operation. The form, the checks and the description for the
/// AI all come from this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(optional_fields = nullable)]
pub struct InputField {
    pub name: FieldName,
    /// The words next to it in the form.
    pub label: String,
    pub accepts: FieldKind,
    /// Tells the model what belongs here, if the label is not enough.
    #[serde(default)]
    pub about: Option<String>,
    /// Used when nothing was given, just as it is here.
    #[serde(default)]
    pub default: Option<Value>,
    /// May stay empty, and a list is empty if nothing in it says anything. An
    /// operation without it and without a default cannot run.
    #[serde(default)]
    pub optional: bool,
    /// Where the launcher looks, in this order, while the person has typed
    /// nothing. What it finds is always shown first, and the source of the value
    /// names it. The AI gets none of this.
    #[serde(default)]
    pub fill_from: Vec<FillFrom>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum FieldKind {
    Text {
        /// Shows a field for several lines.
        #[serde(default)]
        lines: bool,
        #[serde(default = "most_text")]
        longest: u32,
    },
    Integer {
        min: i64,
        max: i64,
    },
    /// An exact number written as text, such as `12.50`.
    Decimal,
    Flag,
    Choice {
        options: Vec<Choice>,
    },
    /// Full paths on this computer. See `capability::is_local_path`.
    Files {
        #[serde(default)]
        folders: bool,
        most: u32,
    },
    /// Several short texts, such as the names to pick from. The form has one on
    /// each line.
    Texts {
        most: u32,
    },
}

/// A little over one million characters, in bytes.
const fn most_text() -> u32 {
    4 * 1024 * 1024
}

/// The longest path either system can handle, in bytes.
const LONGEST_PATH: usize = 32_768 * 3;
const LONGEST_SHORT_TEXT: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    /// Never blank, because that is an empty field, and no other one has it.
    pub value: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FillFrom {
    Selection,
    Clipboard,
    /// The files selected in Finder or File Explorer.
    SelectedFiles,
    /// The folder in front there, or the desktop if there is none.
    FrontFolder,
}

/// Where one value came from. The approval card names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum InputSource {
    Typed,
    Selection,
    Clipboard,
    Files,
    /// The model wrote it.
    Assistant,
    /// An earlier step of the same action found it, for example the file that an
    /// undo is about or the link behind a button.
    Earlier,
    Default,
}

/// The values an operation runs with, each with its source.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct Input {
    pub values: BTreeMap<FieldName, Value>,
    pub sources: BTreeMap<FieldName, InputSource>,
}

impl Input {
    /// Adds one value. The name comes from the code and has to be valid.
    pub fn with(
        mut self,
        name: &'static str,
        value: impl Into<Value>,
        source: InputSource,
    ) -> Self {
        let name = FieldName::fixed(name);
        self.sources.insert(name.clone(), source);
        self.values.insert(name, value.into());
        self
    }

    pub fn has(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    pub fn text(&self, name: &str) -> Result<&str, Problem> {
        match self.values.get(name) {
            Some(Value::Text(text)) => Ok(text),
            other => Err(wrong(name, other)),
        }
    }

    pub fn integer(&self, name: &str) -> Result<i64, Problem> {
        match self.values.get(name) {
            Some(Value::Integer(number)) => Ok(*number),
            other => Err(wrong(name, other)),
        }
    }

    pub fn flag(&self, name: &str) -> Result<bool, Problem> {
        match self.values.get(name) {
            Some(Value::Flag(flag)) => Ok(*flag),
            other => Err(wrong(name, other)),
        }
    }

    pub fn texts(&self, name: &str) -> Result<Vec<&str>, Problem> {
        let Some(Value::List(items)) = self.values.get(name) else {
            return Err(wrong(name, self.values.get(name)));
        };
        items
            .iter()
            .map(|item| match item {
                Value::Text(text) => Ok(text.as_str()),
                other => Err(wrong(name, Some(other))),
            })
            .collect()
    }
}

fn wrong(name: &str, found: Option<&Value>) -> Problem {
    let message = match found {
        None => "This is missing",
        Some(_) => "This has the wrong form",
    };
    Problem::input(name, message)
}

impl InputField {
    pub(super) fn accept(&self, input: &mut Input) -> Result<(), Problem> {
        if let Some(read) = input
            .values
            .get(&self.name)
            .and_then(|value| self.read(value))
        {
            input.values.insert(self.name.clone(), read);
        }
        let given = input.values.get(&self.name);
        if given.is_some_and(|value| self.is_empty(value)) {
            input.values.remove(&self.name);
            input.sources.remove(&self.name);
        }
        if !input.values.contains_key(&self.name) {
            return match &self.default {
                Some(value) => {
                    input.values.insert(self.name.clone(), value.clone());
                    input
                        .sources
                        .insert(self.name.clone(), InputSource::Default);
                    Ok(())
                }
                None if self.optional => Ok(()),
                None => Err(Problem::input(self.name.as_str(), "This is missing")),
            };
        }
        if !input.sources.contains_key(&self.name) {
            return Err(Problem::input(
                self.name.as_str(),
                "Nobody said where this came from",
            ));
        }
        self.fits(&input.values[&self.name])
            .map_err(|message| Problem::input(self.name.as_str(), message))
    }

    /// Turns a value into the form that the operation wants, or nothing if there
    /// is nothing to do. A field of a form gives text, also for a number or a
    /// list, and in a list of texts an empty one says nothing.
    fn read(&self, value: &Value) -> Option<Value> {
        match (&self.accepts, value) {
            (FieldKind::Integer { .. }, Value::Text(text)) => {
                let text = Some(text.trim()).filter(|text| is_decimal(text))?;
                text.parse().map(Value::Integer).ok()
            }
            (FieldKind::Decimal, Value::Text(text)) => Some(text.trim().into()),
            (FieldKind::Texts { .. }, Value::Text(text)) => {
                let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
                Some(lines.collect::<Vec<_>>().into())
            }
            (FieldKind::Texts { .. }, Value::List(items)) => {
                let read = items.iter().filter_map(|item| match item {
                    Value::Text(text) if text.trim().is_empty() => None,
                    Value::Text(text) => Some(text.trim().into()),
                    other => Some(other.clone()),
                });
                Some(Value::List(read.collect()))
            }
            _ => None,
        }
    }

    /// Whether this value says nothing, as an empty field of a form does, or a
    /// list with nothing but empty texts. An empty text is something for a text
    /// only.
    fn is_empty(&self, value: &Value) -> bool {
        let is_blank = |value: &Value| matches!(value, Value::Text(text) if text.trim().is_empty());
        match (&self.accepts, value) {
            (FieldKind::Text { .. } | FieldKind::Flag, _) => false,
            (_, Value::List(items)) => items.iter().all(is_blank),
            (_, value) => is_blank(value),
        }
    }

    fn fits(&self, value: &Value) -> Result<(), String> {
        let short = |items: &[Value], most: u32, longest: usize| {
            if items.len() > most as usize {
                return Err(format!("This takes at most {most}"));
            }
            let fits = |item: &Value| matches!(item, Value::Text(text) if text.len() <= longest);
            if items.iter().all(fits) {
                Ok(())
            } else {
                Err("One of these is too long or not a text".to_owned())
            }
        };
        match (&self.accepts, value) {
            (FieldKind::Text { longest, .. }, Value::Text(text)) => {
                if text.len() <= *longest as usize {
                    Ok(())
                } else {
                    Err("This is too long".into())
                }
            }
            (FieldKind::Integer { min, max }, Value::Integer(number)) => {
                if (min..=max).contains(&number) {
                    Ok(())
                } else {
                    Err(format!("This has to be from {min} to {max}"))
                }
            }
            (FieldKind::Decimal, Value::Text(text)) => {
                if is_decimal(text) {
                    Ok(())
                } else {
                    Err("This has to be a number such as 12.50".into())
                }
            }
            (FieldKind::Flag, Value::Flag(_)) => Ok(()),
            (FieldKind::Choice { options }, Value::Text(text)) => {
                if options.iter().any(|option| option.value == *text) {
                    Ok(())
                } else {
                    Err("This is not one of the choices".into())
                }
            }
            (FieldKind::Files { most, .. }, Value::List(items)) => {
                short(items, *most, LONGEST_PATH)?;
                let local = |item: &Value| matches!(item, Value::Text(path) if is_local_path(path));
                if items.iter().all(local) {
                    Ok(())
                } else {
                    Err("This takes only full paths on this computer".into())
                }
            }
            (FieldKind::Texts { most }, Value::List(items)) => {
                short(items, *most, LONGEST_SHORT_TEXT)
            }
            _ => Err("This has the wrong form".into()),
        }
    }

    pub(super) fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        if self.label.trim().is_empty() {
            faults.push("no label".into());
        }
        if let Some(default) = &self.default {
            let read = self.read(default);
            if self.is_empty(default) || read.is_some_and(|read| read != *default) {
                faults.push("the default is empty, or not in the form that is used".into());
            } else if let Err(message) = self.fits(default) {
                faults.push(format!("the default does not fit: {message}"));
            }
        }
        if self.default.is_some() && self.optional {
            faults.push("an input with a default is never empty, so it is not optional".into());
        }
        match &self.accepts {
            FieldKind::Integer { min, max }
                if min > max || *min < -Value::LARGEST_INTEGER || *max > Value::LARGEST_INTEGER =>
            {
                faults.push("this range has nothing in it or is too large for JavaScript".into());
            }
            FieldKind::Choice { options } => {
                if options.is_empty() {
                    faults.push("nothing to choose from".into());
                }
                let mut seen = BTreeSet::new();
                for Choice { value, title } in options {
                    if value.trim().is_empty() {
                        faults.push("a choice without a value".into());
                    } else if !seen.insert(value) {
                        faults.push(format!("two choices are called {value}"));
                    }
                    if title.trim().is_empty() {
                        faults.push(format!("no title to show for {value}"));
                    }
                }
            }
            _ => {}
        }
        faults
    }
}

/// Digits with at most one point and an optional minus. Turning `1.234,5` or
/// `1e3` into this form is up to the action.
fn is_decimal(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    text.len() <= 100 && number(whole) && number(part)
}
