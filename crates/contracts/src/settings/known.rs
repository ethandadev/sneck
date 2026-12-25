//! Every setting there is. To add one, add a constant and its line in `ALL`,
//! next to the others of its section.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SettingsFile::{Shared, ThisComputer};
use super::{AnySetting, Reading, Setting};
use crate::capability::{KeyCombo, Measures, Modifier, RegionDetails, is_local_path};
use crate::names::AppId;

pub const ALL: &[&dyn AnySetting] = &[
    &AI_RELAXED_READING,
    &CLIPBOARD_IMAGE_MEGABYTES,
    &CLIPBOARD_KEEP,
    &CLIPBOARD_SKIPPED_APPS,
    &COLOR_FORMAT,
    &HOTKEY_OPEN,
    &LOOK_THEME,
    &NOTES_FILE,
    &SEARCH_FUNNY_ACTIONS,
    &TERMINAL_APP,
    &UNITS_TEMPERATURE,
    &UNITS_US_OR_UK,
    &WINDOW_GLASS,
];

/// Lets a model take a step that only reads without a card, as far as
/// `UncheckedCall::by_relaxed_read` allows it. A yes on one computer is none for
/// another one, and a value that cannot be used is taken as no.
pub const AI_RELAXED_READING: Setting<bool> = Setting {
    key: "ai.relaxed-reading",
    file: ThisComputer,
    default: || false,
    read: |value, _| match value.as_bool() {
        Some(value) => Reading::fine(value),
        None => Reading::bad(
            false,
            "The saved value cannot be read, so Sneck asks before each step.",
        ),
    },
};

/// How much space copied images may take before the oldest ones go.
pub const CLIPBOARD_IMAGE_MEGABYTES: Setting<u32> =
    Setting::new("clipboard.image-megabytes", Shared, || 2048);

/// A value that cannot be used is taken as no, because the person may have
/// meant to turn it off.
pub const CLIPBOARD_KEEP: Setting<bool> = Setting {
    key: "clipboard.keep",
    file: Shared,
    default: || true,
    read: |value, _| match value.as_bool() {
        Some(value) => Reading::fine(value),
        None => Reading::bad(false, "The saved value cannot be read, so nothing is kept."),
    },
};

/// Nothing copied while one of these apps is in front is kept. One entry that
/// cannot be used takes nothing away from the others. While there is a problem,
/// keep nothing at all, because an app that has to be skipped can be missing.
pub const CLIPBOARD_SKIPPED_APPS: Setting<BTreeSet<AppId>> = Setting {
    key: "clipboard.skipped-apps",
    file: Shared,
    default: BTreeSet::new,
    read: |value, _| {
        let entries = value.as_array().map(Vec::as_slice).unwrap_or_default();
        let apps: Vec<AppId> = entries
            .iter()
            .filter_map(|entry| AppId::new(entry.as_str()?).ok())
            .collect();
        let complete = value.is_array() && apps.len() == entries.len();
        let apps = apps.into_iter().collect();
        if complete {
            Reading::fine(apps)
        } else {
            Reading::bad(apps, "Not all of this names an app, so nothing is kept")
        }
    },
};

/// How action 67 writes the color that was picked, unless its input names another
/// format. Action 20 shows all of them and may put this one first.
pub const COLOR_FORMAT: Setting<ColorFormat> =
    Setting::new("color.format", Shared, || ColorFormat::Hex);

/// Option+Space on a Mac, Alt+Space on Windows.
pub const HOTKEY_OPEN: Setting<KeyCombo> = Setting {
    key: "hotkey.open",
    file: ThisComputer,
    default: || KeyCombo {
        held: BTreeSet::from([Modifier::Option]),
        key: "space".to_owned(),
    },
    read: |value, default| match value.clone().try_into::<KeyCombo>() {
        Ok(keys) if keys.is_valid() => Reading::fine(keys),
        _ => Reading::bad(default(), "There is no such key"),
    },
};

pub const LOOK_THEME: Setting<ThemeChoice> =
    Setting::new("look.theme", Shared, || ThemeChoice::System);

/// The Markdown file of action 58, as a full path on this computer. Empty until
/// one is chosen.
pub const NOTES_FILE: Setting<String> = Setting {
    key: "notes.file",
    file: ThisComputer,
    default: String::new,
    read: |value, default| match value.as_str() {
        Some(path) if path.is_empty() || is_local_path(path) => Reading::fine(path.to_owned()),
        _ => Reading::bad(default(), "This is no full path on this computer"),
    },
};

/// Off hides all 30 funny actions.
pub const SEARCH_FUNNY_ACTIONS: Setting<bool> =
    Setting::new("search.funny-actions", Shared, || true);

/// The app that action 50 opens a folder in, as an `AppId`. Empty for the one of
/// the system: Terminal on a Mac, and on Windows the terminal that is set there.
pub const TERMINAL_APP: Setting<String> = Setting {
    key: "terminal.app",
    file: ThisComputer,
    default: String::new,
    read: |value, default| match value.as_str() {
        Some(app) if app.is_empty() || AppId::new(app).is_ok() => Reading::fine(app.to_owned()),
        _ => Reading::bad(default(), "This names no app"),
    },
};

/// For action 70.
pub const UNITS_TEMPERATURE: Setting<TemperatureChoice> =
    Setting::new("units.temperature", Shared, || TemperatureChoice::System);

/// What a gallon, a pint and a fluid ounce are for action 61.
pub const UNITS_US_OR_UK: Setting<UsOrUk> =
    Setting::new("units.us-or-uk", Shared, || UsOrUk::System);

/// Glass behind the windows of Sneck. It has an effect only on macOS 26 or later,
/// and only without "Reduce transparency" and without "Increase contrast".
/// `Look::for_windows` decides.
pub const WINDOW_GLASS: Setting<bool> = Setting::new("window.glass", ThisComputer, || true);

/// The names are those of the choices in the actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ColorFormat {
    Hex,
    Rgb,
    Hsl,
    Oklch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum TemperatureChoice {
    System,
    Celsius,
    Fahrenheit,
}

impl TemperatureChoice {
    /// Where the system does not say it, Fahrenheit goes with the US measures.
    pub fn is_fahrenheit(self, region: &RegionDetails) -> bool {
        match self {
            Self::System => region.fahrenheit.unwrap_or(region.measures == Measures::Us),
            Self::Celsius => false,
            Self::Fahrenheit => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum UsOrUk {
    System,
    Us,
    Uk,
}

impl UsOrUk {
    /// A metric region has neither of the two, and gets the US ones.
    pub fn is_uk(self, region: &RegionDetails) -> bool {
        match self {
            Self::System => region.measures == Measures::Uk,
            Self::Us => false,
            Self::Uk => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}
