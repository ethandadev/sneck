use std::collections::BTreeMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Picture, Tint};
use crate::names::HandlerId;
use crate::value::{TextRange, Value};

/// A page to read, or the pane beside a list. Its children come after the
/// Markdown, and `metadata` goes below or beside them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Detail {
    pub title: Option<String>,
    /// More of it is on its way. If it is a whole page, its owner sets this
    /// together with the `LoadState` of the view: true while that is `loading`, or
    /// `partial` and still working.
    pub loading: bool,
    /// HTML in it is shown as text.
    pub markdown: Option<String>,
    /// The pictures that the Markdown shows by their place in this list, the
    /// first one with `![words](sneck-picture:/0)`. That is for everything but a
    /// plain address on the web: a file, an icon, a picture with a size. They are
    /// checked and loaded like all other pictures of a view, so the address
    /// needs no check of its own. A number without a picture shows its words.
    pub pictures: Vec<MarkdownPicture>,
    /// Fetches the pictures that the Markdown names by an address on the web,
    /// through the launcher and never from the interface. Without it each of them
    /// is a link to press. A picture address can carry away anything that is in
    /// the text, so only a view of an extension may set this, and text of a model
    /// never does.
    pub loads_pictures: bool,
}

/// In points. With one of the two, the other follows from the shape of the
/// picture, and none is drawn wider than its page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct MarkdownPicture {
    #[serde(flatten)]
    pub picture: Picture,
    pub width: Option<u16>,
    pub height: Option<u16>,
}

/// Text shown exactly as it is, with nothing cut or tidied up.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ExactText {
    pub label: Option<String>,
    pub text: String,
    /// Uses the font that keeps `1`, `l` and `I` apart.
    pub monospaced: bool,
    /// In order of their start. They can lie inside one another.
    pub marks: Vec<Mark>,
}

/// A highlighted part, such as a match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Mark {
    #[serde(flatten)]
    pub range: TextRange,
    pub tone: Tone,
    /// What it is, in words, because a color alone says nothing to some.
    pub label: String,
}

impl Mark {
    /// Marks a range of bytes. Returns nothing if it does not fall on whole
    /// characters.
    pub fn new(text: &str, bytes: Range<usize>, tone: Tone, label: &str) -> Option<Self> {
        Some(Self {
            range: TextRange::from_bytes(text, bytes)?,
            tone,
            label: label.to_owned(),
        })
    }
}

/// One of our own drawings: a coin, dice, a plant, a race against a glacier.
/// The interface has the drawing under this name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Drawing {
    pub name: String,
    /// The same thing in words, always shown or read aloud.
    pub words: String,
    /// What the drawing needs to know, such as which side the coin shows.
    pub values: BTreeMap<String, Value>,
    /// Gets what the person did in it, such as a reaction time.
    pub on_result: Option<HandlerId>,
}

/// One line with an icon that says how serious it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Notice {
    pub tone: Tone,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Tone {
    Plain,
    Success,
    Warning,
    Danger,
}

/// Facts with a label each.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct Metadata {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct MetadataText {
    pub label: String,
    pub text: Option<String>,
    pub picture: Option<Picture>,
    pub tint: Option<Tint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MetadataLink {
    pub label: String,
    pub text: String,
    pub url: String,
}

/// Its children are the tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MetadataTags {
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Tag {
    pub text: Option<String>,
    pub picture: Option<Picture>,
    pub tint: Option<Tint>,
    pub on_press: Option<HandlerId>,
}
