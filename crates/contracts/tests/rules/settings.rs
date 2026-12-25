use std::collections::BTreeSet;
use std::fmt::Debug;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sneck_contracts::capability::{DateOrder, Measures, RegionDetails, Weekday};
use sneck_contracts::names::{DeviceId, ItemKey, RecordId};
use sneck_contracts::settings::{
    AI_RELAXED_READING, ALL, Alias, CLIPBOARD_KEEP, CLIPBOARD_SKIPPED_APPS, COLOR_FORMAT,
    ColorFormat, Document, Entry, HOTKEY_OPEN, LOOK_THEME, NOTES_FILE, QuickLink, Saved, SavedFile,
    SettingsError, SettingsFile, TERMINAL_APP, TemperatureChoice, ThemeChoice, UNITS_TEMPERATURE,
    UNITS_US_OR_UK, UsOrUk,
};
use sneck_contracts::storage::SyncStamp;
use sneck_contracts::value::Json;

const FILE: &str = "\
version = 1
from_the_future = 2026-12-23T10:00:00Z

[look]
theme = \"dark\"
sparkle = [1, 2.5]

[clipboard]
keep = \"maybe\"
skipped-apps = [\"com.example.vault\", 5]
";

#[test]
fn a_change_keeps_everything_else() {
    let mut file = Document::parse(FILE).unwrap();
    assert_eq!(file.get(&LOOK_THEME).value, ThemeChoice::Dark);
    file.set(&LOOK_THEME, &ThemeChoice::Light).unwrap();
    file.set(&NOTES_FILE, &"/tmp/notes.md".to_owned()).unwrap();

    let expected = FILE.replace("\"dark\"", "\"light\"") + "\n[notes]\nfile = \"/tmp/notes.md\"\n";
    assert_eq!(file.to_text(), expected);
    let again = Document::parse(&file.to_text()).unwrap();
    assert_eq!(again, file);
    assert_eq!(again.get(&NOTES_FILE).value, "/tmp/notes.md");
}

/// Clipboard history protects something, so a mistake in the file never turns it
/// on, and the apps that can be read stay skipped.
#[test]
fn a_value_that_cannot_be_used_gives_the_safe_side_and_stays() {
    let file = Document::parse(FILE).unwrap();
    let reading = file.get(&CLIPBOARD_KEEP);
    assert!(!reading.value);
    assert_eq!(
        reading.problem.as_deref(),
        Some("The saved value cannot be read, so nothing is kept.")
    );
    assert!(file.to_text().contains("keep = \"maybe\""));

    let skipped = file.get(&CLIPBOARD_SKIPPED_APPS);
    let apps: Vec<_> = skipped.value.iter().map(|app| app.as_str()).collect();
    assert_eq!(apps, ["com.example.vault"]);
    assert!(skipped.problem.is_some());

    let wrong = Document::parse("[hotkey.open]\nheld = []\nkey = \"warp\"").unwrap();
    let keys = wrong.get(&HOTKEY_OPEN);
    assert_eq!(keys.value, (HOTKEY_OPEN.default)());
    assert!(keys.problem.is_some());

    // One app where a list belongs is still an app that somebody wants skipped.
    let one = Document::parse("clipboard.skipped-apps = \"com.example.bank\"").unwrap();
    assert!(one.get(&CLIPBOARD_SKIPPED_APPS).problem.is_some());

    let theme = Document::parse("look.theme = 5").unwrap().get(&LOOK_THEME);
    assert_eq!(theme.value, ThemeChoice::System);
    assert!(theme.problem.is_some());

    let missing = Document::new().get(&CLIPBOARD_KEEP);
    assert_eq!((missing.value, missing.problem), (true, None));
}

/// `[[clipboard]]` is an easy mistake for `[clipboard]`, and without a word about
/// it `keep = false` would count for nothing.
#[test]
fn a_section_that_is_none_is_a_problem_for_each_of_its_settings() {
    for setting in ALL {
        let (section, name) = setting.key().split_once('.').unwrap();
        for text in [
            format!("[[{section}]]\n{name} = 1"),
            format!("{section} = \"a\""),
            format!("{section} = false"),
        ] {
            let mut file = Document::parse(&text).unwrap();
            let reading = setting.read(&file);
            assert!(reading.problem.is_some(), "{text}");
            let saved = setting.change(&mut file, Some(reading.value));
            assert!(matches!(saved, Err(SettingsError::InTheWay(_))), "{text}");
        }
        let empty = Document::parse(&format!("[{section}]")).unwrap();
        assert_eq!(setting.read(&empty).problem, None, "{section}");
    }
    let file = Document::parse("[[clipboard]]\nkeep = false").unwrap();
    assert!(!file.get(&CLIPBOARD_KEEP).value);
}

/// Nobody gets a step without a card by a mistake in the file.
#[test]
fn reading_is_relaxed_only_after_a_clear_yes() {
    assert_eq!(AI_RELAXED_READING.file, SettingsFile::ThisComputer);
    for (text, value, is_fine) in [
        ("", false, true),
        ("ai.relaxed-reading = false", false, true),
        ("ai.relaxed-reading = true", true, true),
        ("ai.relaxed-reading = \"true\"", false, false),
        ("ai.relaxed-reading = 1", false, false),
        ("[ai.relaxed-reading]", false, false),
        ("[[ai]]\nrelaxed-reading = true", false, false),
    ] {
        let reading = Document::parse(text).unwrap().get(&AI_RELAXED_READING);
        assert_eq!(reading.value, value, "{text}");
        assert_eq!(reading.problem.is_none(), is_fine, "{text}");
    }
}

/// The action writes to this file, and a path on a server would already connect
/// there.
#[test]
fn the_notes_file_is_on_this_computer() {
    let read = |path: &str| {
        let mut file = Document::new();
        let set = file.set(&NOTES_FILE, &path.to_owned());
        let quoted = toml::Value::from(path);
        let by_hand = Document::parse(&format!("notes.file = {quoted}")).unwrap();
        let reading = by_hand.get(&NOTES_FILE);
        assert_eq!(set.is_ok(), reading.problem.is_none(), "{path}");
        (reading.value, reading.problem.is_some())
    };
    for good in ["", "/Users/me/notes.md", r"C:\Users\me\notes.md"] {
        assert_eq!(read(good), (good.to_owned(), false));
    }
    for bad in [
        "//evil.example/share/notes.md",
        r"\\evil.example\share\notes.md",
        "/net/evil.example/notes.md",
        "notes.md",
        "~/notes.md",
        " ",
    ] {
        assert_eq!(read(bad), (String::new(), true), "{bad}");
    }
    let number = Document::parse("notes.file = 5").unwrap();
    assert!(number.get(&NOTES_FILE).problem.is_some());
}

#[test]
fn the_terminal_is_an_app_or_the_one_of_the_system() {
    let read = |app: &str| {
        let mut file = Document::new();
        let set = file.set(&TERMINAL_APP, &app.to_owned());
        let quoted = toml::Value::from(app);
        let by_hand = Document::parse(&format!("terminal.app = {quoted}")).unwrap();
        let reading = by_hand.get(&TERMINAL_APP);
        assert_eq!(set.is_ok(), reading.problem.is_none(), "{app}");
        (reading.value, reading.problem.is_some())
    };
    for good in [
        "",
        "com.example.terminal",
        r"C:\Program Files\Terminal\terminal.exe",
        "Example.Terminal_8wekyb3d8bbwe!App",
    ] {
        assert_eq!(read(good), (good.to_owned(), false));
    }
    for bad in [r"\\evil.example\share\terminal.exe", "https://example.com/"] {
        assert_eq!(read(bad), (String::new(), true), "{bad}");
    }
}

#[test]
fn the_units_follow_the_system_until_the_person_picks_them() {
    let region = |measures, fahrenheit| RegionDetails {
        locale: "en".to_owned(),
        currency: None,
        first_weekday: Weekday::Monday,
        decimal_mark: '.',
        grouping_mark: None,
        date_order: DateOrder::DayMonthYear,
        clock_24: true,
        fahrenheit,
        measures,
    };
    let file = Document::new();
    let (temperature, us_or_uk) = (
        file.get(&UNITS_TEMPERATURE).value,
        file.get(&UNITS_US_OR_UK).value,
    );
    for (measures, says, fahrenheit, uk) in [
        (Measures::Metric, None, false, false),
        (Measures::Us, None, true, false),
        (Measures::Uk, None, false, true),
        (Measures::Us, Some(false), false, false),
        (Measures::Metric, Some(true), true, false),
    ] {
        let region = region(measures, says);
        assert_eq!(temperature.is_fahrenheit(&region), fahrenheit, "{region:?}");
        assert_eq!(us_or_uk.is_uk(&region), uk, "{region:?}");
        assert!(!TemperatureChoice::Celsius.is_fahrenheit(&region));
        assert!(TemperatureChoice::Fahrenheit.is_fahrenheit(&region));
        assert!(!UsOrUk::Us.is_uk(&region));
        assert!(UsOrUk::Uk.is_uk(&region));
    }
}

#[test]
fn colors_are_hex_until_the_person_picks_another_format() {
    let read = |text: &str| Document::parse(text).unwrap().get(&COLOR_FORMAT);
    for (text, format, is_fine) in [
        ("", ColorFormat::Hex, true),
        ("color.format = \"hex\"", ColorFormat::Hex, true),
        ("color.format = \"rgb\"", ColorFormat::Rgb, true),
        ("color.format = \"hsl\"", ColorFormat::Hsl, true),
        ("color.format = \"oklch\"", ColorFormat::Oklch, true),
        ("color.format = \"RGB\"", ColorFormat::Hex, false),
        ("color.format = 3", ColorFormat::Hex, false),
    ] {
        let reading = read(text);
        assert_eq!(reading.value, format, "{text}");
        assert_eq!(reading.problem.is_none(), is_fine, "{text}");
    }
}

/// The settings window knows a setting only by its key.
#[test]
fn a_setting_is_read_and_changed_without_its_type() {
    let named = |key: &str| *ALL.iter().find(|one| one.key() == key).unwrap();
    let theme = named("look.theme");
    let mut file = Document::new();
    assert_eq!(theme.read(&file).value, Json(json!("system")));
    theme.change(&mut file, Some(Json(json!("dark")))).unwrap();
    assert_eq!(file.get(&LOOK_THEME).value, ThemeChoice::Dark);

    let before = file.clone();
    for (key, wrong) in [
        ("look.theme", json!("blue")),
        ("clipboard.keep", json!("yes")),
        ("hotkey.open", json!({"held": [], "key": "warp"})),
    ] {
        let refused = named(key).change(&mut file, Some(Json(wrong)));
        assert!(matches!(refused, Err(SettingsError::BadValue(_))), "{key}");
    }
    assert_eq!(file, before);

    theme.change(&mut file, None).unwrap();
    assert_eq!(file.get(&LOOK_THEME).value, ThemeChoice::System);
    named("notes.file").change(&mut file, None).unwrap();
    assert!(!file.to_text().contains("notes"));
}

/// A file without a version is one of version 1, and an old one does not get a
/// new number without being upgraded.
#[test]
fn a_file_without_a_version_is_version_1() {
    let mut file = Document::parse("[look]\ntheme = \"dark\"\n").unwrap();
    file.set(&LOOK_THEME, &ThemeChoice::Light).unwrap();
    assert!(file.to_text().contains("version = 1"));
}

#[test]
fn a_newer_file_is_read_and_never_written() {
    let mut file = Document::parse(&FILE.replace("version = 1", "version = 2")).unwrap();
    assert_eq!(file.get(&LOOK_THEME).value, ThemeChoice::Dark);
    let before = file.clone();
    let refused = file.set(&LOOK_THEME, &ThemeChoice::Light);
    assert_eq!(refused, Err(SettingsError::Newer { found: 2 }));
    assert_eq!(file, before);
}

#[test]
fn a_value_where_a_section_belongs_is_not_overwritten() {
    let mut file = Document::parse("look = 5").unwrap();
    let refused = file.set(&LOOK_THEME, &ThemeChoice::Light);
    assert_eq!(refused, Err(SettingsError::InTheWay("look.theme")));
    assert_eq!(file.to_text(), "look = 5\n");
}

#[test]
fn a_broken_file_is_an_error_and_not_an_empty_one() {
    for text in [
        "[look",
        "version = \"1\"",
        "version = 0",
        "version = -1",
        // One more than fits, and as 32 bits it would be version 1.
        "version = 4294967296",
        "version = 4294967297",
    ] {
        let read = Document::parse(text);
        assert!(matches!(read, Err(SettingsError::BadToml(_))), "{text}");
        let read = SavedFile::<Alias>::parse(text);
        assert!(matches!(read, Err(SettingsError::BadToml(_))), "{text}");
    }
    let read = SavedFile::<Alias>::parse("items = \"x\"");
    assert!(matches!(read, Err(SettingsError::BadToml(_))));
}

#[test]
fn a_new_file_says_its_version() {
    let mut file = Document::new();
    file.set(&CLIPBOARD_KEEP, &false).unwrap();
    let text = file.to_text();
    assert!(text.contains("version = 1"), "{text}");
    assert_eq!(Document::parse(&text).unwrap(), file);
}

#[test]
fn every_setting_is_listed_once_as_section_and_name() {
    let keys: BTreeSet<_> = ALL.iter().map(|setting| setting.key()).collect();
    assert_eq!(keys.len(), ALL.len());
    for key in keys {
        assert_eq!(key.split('.').count(), 2, "{key}");
        assert!(
            key.bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'-' | b'.')),
            "{key}"
        );
    }
}

/// What belongs to one computer never gets into the file that all of them share,
/// so a setting moves to the other file only on purpose.
#[test]
fn each_setting_is_in_the_file_that_is_written_here() {
    use SettingsFile::{Shared, ThisComputer};
    let files: Vec<_> = ALL.iter().map(|one| (one.key(), one.file())).collect();
    let expected = [
        ("ai.relaxed-reading", ThisComputer),
        ("clipboard.image-megabytes", Shared),
        ("clipboard.keep", Shared),
        ("clipboard.skipped-apps", Shared),
        ("color.format", Shared),
        ("hotkey.open", ThisComputer),
        ("look.theme", Shared),
        ("notes.file", ThisComputer),
        ("search.funny-actions", Shared),
        ("terminal.app", ThisComputer),
        ("units.temperature", Shared),
        ("units.us-or-uk", Shared),
        ("window.glass", ThisComputer),
    ];
    assert_eq!(files, expected);
}

#[test]
fn saved_items_keep_what_a_newer_version_added() {
    let text = "\
version = 1
added = 2026-12-23

[[items]]
id = \"r1\"
word = \"coin\"
item = \"action:flip-a-coin\"
color = \"red\"
added = 2026-12-23
seen = { first = 2026-12-23T10:00:00Z, at = [10:00:00, 2026-12-23T10:00:00] }

[[items]]
word = \"written by hand\"
item = \"action:flip-a-coin\"

[[items]]
word = 5
";
    let file = SavedFile::<Alias>::parse(text).unwrap();
    let [Saved::Entry(first), Saved::Entry(by_hand), Saved::Kept(_)] = &file.items[..] else {
        panic!("{file:?}");
    };
    assert_eq!(first.content.word, "coin");
    assert_eq!((&by_hand.id, by_hand.needs_stamp()), (&None, true));
    let read = |text: &str| text.parse::<toml::Table>().unwrap();
    assert_eq!(read(&file.to_text().unwrap()), read(text));

    let again = SavedFile::<Alias>::parse(&file.to_text().unwrap()).unwrap();
    assert_eq!(again, file);

    let newer = text.replace("version = 1", "version = 2");
    let newer = SavedFile::<Alias>::parse(&newer).unwrap();
    assert_eq!(newer.to_text(), Err(SettingsError::Newer { found: 2 }));
}

/// Code could put a field of the entry there too. What the entry says counts.
#[test]
fn what_is_unknown_never_replaces_a_field() {
    let entry = Entry {
        id: None,
        stamp: None,
        content: Alias {
            word: "mail".to_owned(),
            item: ItemKey::fixed("action:open-mail"),
        },
        other: toml::Table::from_iter([
            ("word".to_owned(), "other".into()),
            ("color".to_owned(), "red".into()),
        ]),
    };
    let mut file = SavedFile::new();
    file.items.push(Saved::Entry(entry));
    let text = file.to_text().unwrap();
    assert!(text.contains("word = \"mail\"") && text.contains("color = \"red\""));
}

/// Somebody who edits the file by hand does not know about stamps, and the edit
/// still has to reach the other computers.
#[test]
fn an_edit_by_hand_is_noticed() {
    let mut entry = Entry {
        id: Some(RecordId::fixed("r1")),
        stamp: None,
        content: QuickLink {
            title: "Search the docs".to_owned(),
            link: "https://example.com/?q={text}".to_owned(),
            with: None,
            keywords: Vec::new(),
        },
        other: toml::Table::new(),
    };
    entry.stamp = Some(SyncStamp {
        order: 1,
        device: DeviceId::fixed("d1"),
        content: entry.content_hash().unwrap(),
        deleted_at: None,
    });
    let mut file = SavedFile::new();
    file.items.push(Saved::Entry(entry));
    let text = file.to_text().unwrap();
    let needs_stamp = |text: &str| {
        let file = SavedFile::<QuickLink>::parse(text).unwrap();
        let [Saved::Entry(entry)] = &file.items[..] else {
            panic!("{file:?}");
        };
        entry.needs_stamp()
    };
    assert!(!needs_stamp(&text));
    assert!(needs_stamp(&text.replace("example.com", "example.org")));
    assert!(needs_stamp(
        &text.replace("title =", "color = \"red\"\ntitle =")
    ));
}

/// `QuickLink` as three other versions of Sneck know it.
#[derive(Debug, Serialize, Deserialize)]
struct WithColor {
    title: String,
    link: String,
    #[serde(default)]
    keywords: Vec<String>,
    color: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct WithPlaces {
    #[serde(default)]
    places: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    link: String,
    title: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct WithSize {
    title: String,
    link: String,
    #[serde(default = "usual_size")]
    size: u32,
    #[serde(default)]
    keywords: Vec<String>,
}

fn usual_size() -> u32 {
    3
}

/// Two computers can have two versions. An entry that nobody touched must not
/// look like an edit to either, because its new stamp could win over a real one.
#[test]
fn every_version_gets_the_same_hash_for_the_same_entry() {
    fn hash<T: Serialize + DeserializeOwned + Debug>(entry: &str) -> String {
        let text = format!("[[items]]\n{entry}");
        let file = SavedFile::<T>::parse(&text).unwrap();
        let hash = |file: &SavedFile<T>| {
            let [Saved::Entry(entry)] = &file.items[..] else {
                panic!("{file:?}");
            };
            entry.content_hash().unwrap()
        };
        let again = SavedFile::parse(&file.to_text().unwrap()).unwrap();
        assert_eq!(hash(&file), hash(&again));
        hash(&file).as_str().to_owned()
    }

    let plain = "title = \"Docs\"\nlink = \"https://example.com/\"";
    let with = |more: &str| format!("{plain}\n{more}");
    for (entry, same) in [
        (plain.to_owned(), true),
        (with("keywords = []"), true),
        (with("id = \"r1\""), true),
        (with("keywords = [\"help\"]"), false),
        (with("with = \"com.example.browser\""), false),
        (with("color = \"red\""), false),
        (with("places = [\"work\"]"), false),
        (with("size = 4"), false),
        (with("added = 2026-12-23"), false),
    ] {
        let expected = hash::<QuickLink>(&entry);
        assert_eq!(expected == hash::<QuickLink>(plain), same, "{entry}");
        assert_eq!(hash::<WithColor>(&entry), expected, "{entry}");
        assert_eq!(hash::<WithPlaces>(&entry), expected, "{entry}");
        assert_eq!(hash::<WithSize>(&entry), expected, "{entry}");
    }
    let date = hash::<QuickLink>(&with("added = 2026-12-23"));
    let text = hash::<QuickLink>(&with("added = \"2026-12-23\""));
    assert_ne!(date, text);
}

/// Stamps are written from the first version on, so what they hold can never
/// change by accident.
#[test]
fn the_hash_of_a_known_entry_never_changes() {
    let text = "\
[[items]]
id = \"r1\"
title = \"Docs\"
link = \"https://example.com/\"
keywords = [\"help\"]
added = 2026-12-23
";
    let file = SavedFile::<QuickLink>::parse(text).unwrap();
    let [Saved::Entry(entry)] = &file.items[..] else {
        panic!("{file:?}");
    };
    assert_eq!(
        entry.content_hash().unwrap().as_str(),
        "0875fb843bebe5516cba07bb265c5e91d78220c5335c6f0cd3b72664ad75ae56"
    );
}
