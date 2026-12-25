//! What people type, and the action that they want.

use sneck_contracts::action::ActionSpec;
use sneck_contracts::system::System;

/// The words of everyday searches, with the number of the action to find. Whoever
/// adds an action or takes a keyword away can see here what still has to work.
const EVERYDAY: &[(u16, &[&str])] = &[
    (
        1,
        &[
            "all caps",
            "uppercase",
            "change to upper case",
            "title case",
            "capitalize",
        ],
    ),
    (
        2,
        &[
            "word counter",
            "word count",
            "character count",
            "how many words",
        ],
    ),
    (
        3,
        &[
            "remove extra spaces",
            "trim whitespace",
            "remove blank lines",
        ],
    ),
    (4, &["sort a list", "sort alphabetically", "a to z"]),
    (5, &["remove duplicates", "dedupe", "unique lines"]),
    (
        6,
        &["paste without formatting", "plain text", "paste plain"],
    ),
    (7, &["diff", "compare text", "text diff"]),
    (8, &["search and replace", "replace text", "find replace"]),
    (9, &["extract emails", "get links from text", "find links"]),
    (10, &["remove tracking", "clean url", "utm"]),
    (
        11,
        &[
            "json formatter",
            "pretty print json",
            "json validator",
            "minify json",
        ],
    ),
    (12, &["base64", "decode base64", "base64 encoder"]),
    (13, &["url encode", "url decode", "percent encoding"]),
    (14, &["jwt", "decode token", "json web token"]),
    (15, &["guid", "uuid", "uuid generator"]),
    (16, &["sha256", "md5", "checksum", "file hash"]),
    (
        17,
        &[
            "epoch",
            "unix time",
            "unix timestamp",
            "timestamp converter",
        ],
    ),
    (18, &["regex tester", "test regex", "regexp"]),
    (19, &["cron", "crontab", "cron expression"]),
    (20, &["hex to rgb", "color converter", "rgb to hex"]),
    (21, &["contrast checker", "color contrast", "wcag"]),
    (
        22,
        &["binary to decimal", "decimal to hex", "hex to decimal"],
    ),
    (23, &["404", "http status", "error 500", "status codes"]),
    (24, &["open ports", "port in use", "localhost", "kill port"]),
    (25, &["json to yaml", "yaml to json", "toml to json"]),
    (
        26,
        &["don't sleep", "stay awake", "keep awake", "caffeinate"],
    ),
    (
        27,
        &["lock", "lock screen", "lock computer", "lock my computer"],
    ),
    (28, &["sleep", "go to sleep", "suspend"]),
    (29, &["dark mode", "light mode", "dark theme"]),
    (
        30,
        &["volume", "volume up", "volume down", "mute sound", "sound"],
    ),
    (
        31,
        &[
            "shutdown",
            "shut down",
            "restart",
            "reboot",
            "logout",
            "sign out",
            "turn off computer",
        ],
    ),
    (
        32,
        &["mute mic", "unmute mic", "microphone", "mute microphone"],
    ),
    (33, &["empty bin", "empty trash", "empty recycle bin"]),
    (
        34,
        &["eject usb", "eject", "safely remove usb", "unmount drive"],
    ),
    (35, &["kill app", "force quit", "close app", "end task"]),
    (36, &["close all apps", "quit all", "close everything"]),
    (
        37,
        &[
            "system info",
            "about this mac",
            "about this pc",
            "computer specs",
            "battery",
        ],
    ),
    (
        38,
        &[
            "task manager",
            "activity monitor",
            "cpu usage",
            "memory usage",
        ],
    ),
    (39, &["my ip", "ip address", "dns", "what is my ip"]),
    (40, &["restart explorer", "restart finder"]),
    (41, &["new file", "create file", "new text file"]),
    (
        42,
        &[
            "remove location from photo",
            "remove exif",
            "strip metadata",
        ],
    ),
    (43, &["batch rename", "rename files", "bulk rename"]),
    (44, &["zip", "zip files", "compress", "archive"]),
    (45, &["make image smaller", "resize image", "resize photo"]),
    (
        46,
        &[
            "jpg to png",
            "png to jpg",
            "convert image",
            "image converter",
        ],
    ),
    (47, &["merge pdf", "combine pdf", "join pdf"]),
    (
        48,
        &[
            "disk usage",
            "large files",
            "biggest files",
            "what is taking up space",
        ],
    ),
    (
        49,
        &["duplicate photos", "duplicate files", "find duplicates"],
    ),
    (
        50,
        &[
            "cmd",
            "powershell",
            "terminal",
            "command prompt",
            "open terminal",
        ],
    ),
    (
        51,
        &["set a timer", "timer", "countdown timer", "egg timer"],
    ),
    (52, &["stopwatch", "lap timer"]),
    (53, &["focus timer", "focus session", "break timer"]),
    (
        54,
        &["remind me", "reminder", "set a reminder", "set an alarm"],
    ),
    (
        55,
        &[
            "timezone",
            "world clock",
            "time difference",
            "time zone converter",
        ],
    ),
    (
        56,
        &[
            "days until",
            "days between dates",
            "how many days",
            "date calculator",
        ],
    ),
    (57, &["todo", "to do list", "add task", "shopping list"]),
    (58, &["take a note", "new note", "quick note"]),
    (
        59,
        &["time tracker", "time tracking", "timesheet", "track hours"],
    ),
    (60, &["what week is it", "week number", "calendar"]),
    (
        61,
        &[
            "kg to lbs",
            "cm to inches",
            "miles to km",
            "celsius to fahrenheit",
            "unit converter",
            "mb to gb",
        ],
    ),
    (
        62,
        &[
            "usd to eur",
            "dollars to euros",
            "currency converter",
            "exchange rate",
        ],
    ),
    (63, &["tip calculator", "split bill", "split the check"]),
    (64, &["text to speech", "read aloud", "tts", "speak text"]),
    (65, &["qr code generator", "make qr code", "create qr code"]),
    (66, &["scan qr code", "qr scanner", "read qr code"]),
    (67, &["color picker", "eyedropper", "pick color"]),
    (68, &["copy text from image", "ocr", "text from screenshot"]),
    (
        69,
        &["password generator", "new password", "strong password"],
    ),
    (
        70,
        &["will it rain", "weather", "weather tomorrow", "forecast"],
    ),
    (71, &["flip a coin", "coin toss", "heads or tails"]),
    (72, &["roll a die", "roll dice", "d20"]),
    (73, &["fortune teller", "yes or no", "crystal ball"]),
    (74, &["random choice", "what to eat", "choose for me"]),
    (75, &["rock paper scissors", "rps"]),
    (76, &["plant", "water my plant"]),
    (77, &["guess the number", "number game"]),
    (78, &["reaction time", "reaction test", "reflex test"]),
    (79, &["typing test", "wpm", "typing speed"]),
    (80, &["who is right", "settle argument"]),
    (81, &["meeting excuse", "skip a meeting", "running late"]),
    (82, &["promotion", "job title"]),
    (83, &["office speak", "corporate speak", "buzzwords"]),
    (84, &["meeting cost", "meeting cost calculator"]),
    (85, &["how long will it take", "estimate"]),
    (86, &["whose fault", "blame"]),
    (87, &["commit message", "funny commit message"]),
    (88, &["bingo", "buzzword bingo"]),
    (89, &["look busy", "fake progress bar", "pretend to work"]),
    (90, &["resignation letter", "resign"]),
    (91, &["sarcastic text", "mocking text"]),
    (92, &["upside down text", "flip text", "mirror text"]),
    (93, &["pirate", "talk like a pirate", "pirate translator"]),
    (94, &["morse code", "morse code translator", "sos"]),
    (95, &["glitch text", "creepy text", "cursed text"]),
    (96, &["rubber duck", "stuck on a bug"]),
    (97, &["confetti", "celebrate", "parade"]),
    (98, &["glacier", "race"]),
    (99, &["sad trombone", "trombone"]),
    (100, &["do nothing", "take a break"]),
];

/// No action does this, so it has to find nothing and not something that only
/// looks right. None of them reads HEIC pictures.
const NOTHING: &[&str] = &["heic to jpg"];

/// Every search that the entry of its action has no word for. Search looks at
/// the title and the keywords and wants each typed word there. That crate also
/// forgives typos, which this does not, so what works here works there.
pub fn missed(specs: &[ActionSpec]) -> Vec<String> {
    let mut missed = Vec::new();
    for (number, searches) in EVERYDAY {
        // Another rule finds a missing one.
        let Some(spec) = specs.iter().find(|spec| spec.number == Some(*number)) else {
            continue;
        };
        for typed in *searches {
            if !System::ALL
                .iter()
                .all(|system| has_words(spec, *system, typed))
            {
                missed.push(format!("{typed} does not find {number} {}", spec.id));
            }
        }
    }
    for typed in NOTHING {
        for spec in specs {
            if System::ALL
                .iter()
                .any(|system| has_words(spec, *system, typed))
            {
                missed.push(format!("{typed} finds {}, which does not do that", spec.id));
            }
        }
    }
    missed
}

fn has_words(spec: &ActionSpec, system: System, typed: &str) -> bool {
    let texts = spec.keywords.iter().chain([spec.title.on(system)]);
    let known: Vec<String> = texts.flat_map(|text| words(text)).collect();
    words(typed)
        .iter()
        .all(|word| known.iter().any(|known| known.starts_with(word)))
}

fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace('\'', "");
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(str::to_owned).collect()
}

#[test]
fn there_are_enough_searches() {
    let count: usize = EVERYDAY.iter().map(|(_, searches)| searches.len()).sum();
    assert!(count >= 100, "{count}");
    let numbers: Vec<u16> = EVERYDAY.iter().map(|(number, _)| *number).collect();
    assert_eq!(numbers, (1..=100).collect::<Vec<_>>());
}
