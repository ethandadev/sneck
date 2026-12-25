//! Action 91: Make text sarcastic. The second half of the file is shared by
//! actions 91 to 96, 99 and 100.

use std::collections::HashSet;
use std::num::NonZeroU32;

use thiserror::Error;
use unicode_normalization::char::is_combining_mark;

use super::a093_rewrite_as_a_pirate::links_and_code;

pub const HINT: &str = "Type a sentence that deserves it";
pub const COPIED: &str = "Copied, bumps included.";

const RAISED: &str = "{n} letters were raised. None had applied.";
const RAISED_ONE: &str = "1 letter was raised. It had not applied.";
const STARTS_SMALL: &str = "Every word starts small. This is policy.";
const LINES: [&str; 12] = [
    "All letters are present. None are convinced.",
    "Volume unchanged. Tone adjusted.",
    "The sincerity has been put into storage.",
    "The letters take turns, which is more than most meetings manage.",
    "Any praise in this text is now decorative.",
    "No longer valid as an apology.",
    "The text now nods while disagreeing.",
    "The Caps Lock key was not needed. It is taking this well.",
    "The words are all here. The meaning left by another door.",
    "Please allow a moment for the tone to set.",
    "The surface is uneven, as requested.",
    "The original was not touched. It is still the serious one.",
];
const HAS_NUMBER: &str = "The numbers can still be trusted.";
const HAS_SHORT_WORD: &str = "One-letter words stay small. They have nobody to take turns with.";
const CAPITAL_ASKED: &str = "One capital asked to stay small. The request was refused.";
const RARE: [&str; 2] = [
    "A trace of sincerity was found near the end and left in place.",
    "The small letters report that they were not consulted.",
];
const LINKS_MAY_BREAK: &str = "Links and code may stop working like this. Keep the original.";
const ONE_LEFT_ALONE: &str =
    "1 letter was left alone, because its other size needs more than one character: {list}";
const LEFT_ALONE: &str =
    "{n} letters were left alone, because their other size needs more than one character: {list}";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SarcasmError {
    #[error("{}", TYPE_SOMETHING)]
    Empty,
    #[error("{}", TOO_LONG)]
    TooLong,
    #[error("There are no small and capital letters here to alternate.")]
    NothingToChange,
}

impl SarcasmError {
    /// Shown first, with the text of the error under it. A text that is too long
    /// has none.
    pub fn title(self) -> Option<&'static str> {
        match self {
            Self::Empty => Some("Nothing to be sarcastic about yet"),
            Self::TooLong => None,
            Self::NothingToChange => Some("Nothing to change"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sarcastic {
    pub text: String,
    /// How many letters are capitals because it was their turn.
    pub raised: usize,
    /// Every letter that has no other size of one character, once.
    pub left_alone: Vec<char>,
    has_number: bool,
    has_short_word: bool,
    has_link_or_code: bool,
}

/// Alternates small and capital letters. Every word starts small.
pub fn make_sarcastic(text: &str) -> Result<Sarcastic, SarcasmError> {
    if text.len() > MAX_BYTES {
        return Err(SarcasmError::TooLong);
    }
    if text.trim().is_empty() {
        return Err(SarcasmError::Empty);
    }
    let mut result = Sarcastic {
        text: String::with_capacity(text.len()),
        raised: 0,
        left_alone: Vec::new(),
        has_number: text.contains(char::is_numeric),
        has_short_word: false,
        has_link_or_code: links_and_code(text).iter().any(|found| found.certain),
    };
    let mut changeable = 0;
    // Each piece is a word with the one space, tab or line break after it.
    for word in text.split_inclusive(char::is_whitespace) {
        let mut turn = 0;
        for (at, letter) in word.char_indices() {
            match sizes(letter) {
                Sizes::Both { small, capital } => {
                    if turn % 2 == 1 {
                        result.raised += 1;
                        result.text.push(capital);
                    } else if letter == '\u{3a3}' && turn > 0 && ends_word(&word[at..]) {
                        result.text.push('\u{3c2}'); // the sigma at the end of a word
                    } else {
                        result.text.push(small);
                    }
                    turn += 1;
                }
                Sizes::OnlySmall(small) => result.text.push(small),
                Sizes::Longer => {
                    if !result.left_alone.contains(&letter) {
                        result.left_alone.push(letter);
                    }
                    result.text.push(letter);
                }
                Sizes::One => result.text.push(letter),
            }
        }
        changeable += turn;
        result.has_short_word |=
            turn == 1 && word.chars().filter(|c| c.is_alphanumeric()).count() == 1;
    }
    if changeable == 0 {
        return Err(SarcasmError::NothingToChange);
    }
    Ok(result)
}

enum Sizes {
    Both {
        small: char,
        capital: char,
    },
    /// The capital sharp s. Its small form has no capital of one character, so it
    /// takes no turn. Otherwise a second run would change the letters after it.
    OnlySmall(char),
    /// A form of it is longer than one character, such as SS for the sharp s.
    Longer,
    /// Not a letter, or a letter of a script without capitals.
    One,
}

fn sizes(letter: char) -> Sizes {
    fn single(mut form: impl Iterator<Item = char>) -> Option<char> {
        form.next().filter(|_| form.next().is_none())
    }
    if !is_letter(letter) {
        return Sizes::One;
    }
    match (single(letter.to_lowercase()), single(letter.to_uppercase())) {
        (Some(small), Some(capital)) if small == capital => Sizes::One,
        (Some(small), Some(_)) if single(small.to_uppercase()).is_none() => Sizes::OnlySmall(small),
        (Some(small), Some(capital)) if single(capital.to_lowercase()).is_some() => {
            Sizes::Both { small, capital }
        }
        _ => Sizes::Longer,
    }
}

/// Whether no other letter of the word follows its first character.
fn ends_word(rest: &str) -> bool {
    rest.chars()
        .skip(1)
        .find(|c| !is_combining_mark(*c) && !is_apostrophe(*c))
        .is_none_or(|c| !is_letter(c))
}

impl Sarcastic {
    pub fn remarks(&self, shown: &mut Shown, chance: &mut Chance<'_>) -> Remarks {
        let mut notices = Vec::new();
        if self.has_link_or_code {
            notices.push(LINKS_MAY_BREAK.to_owned());
        }
        notices.extend(about(&self.left_alone, ONE_LEFT_ALONE, LEFT_ALONE));

        let fitting = that_fit(&[
            (self.has_number, HAS_NUMBER),
            (self.has_short_word, HAS_SHORT_WORD),
        ]);
        let mut rare = RARE.to_vec();
        rare.extend(that_fit(&[(self.raised > 0, CAPITAL_ASKED)]));
        let mut lines = LINES.to_vec();
        lines.extend(that_fit(&[
            (self.raised > 1, RAISED),
            (self.raised == 1, RAISED_ONE),
            (self.left_alone.is_empty(), STARTS_SMALL),
        ]));
        let line = shown.next(&fitting, &rare, &lines, chance);
        Remarks {
            notices,
            line: line.map(|line| line.replace("{n}", &with_commas(self.raised))),
        }
    }
}

// Shared by actions 91 to 95: where the text comes from and where it goes.

/// Stands under the title of every empty view.
pub(super) const TYPE_SOMETHING: &str = "Type some text, or select or copy some first.";

/// The longest text that actions 91 to 94 take, in bytes. Even one of this size
/// takes about a second at most, so there is no way to stop them.
pub const MAX_BYTES: usize = 1_000_000;
pub(super) const TOO_LONG: &str = "This text is larger than 1 MB. Use a smaller part of it.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Typed,
    Selection,
    Clipboard,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Typed => "What you typed",
            Self::Selection => "The selected text",
            Self::Clipboard => "The text on the clipboard",
        }
    }
}

/// Why text could not be read or handed over. `permission` is the name that the
/// running version of macOS uses.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HandoverError {
    #[error("The clipboard holds no text. Copy some, or type it here.")]
    NoTextOnClipboard,
    #[error(
        "Sneck cannot read selected text without {permission}. Type or copy it, or turn that on in System Settings."
    )]
    SelectionNotAllowed { permission: String },
    #[error(
        "macOS did not let Sneck read the clipboard. Type the text here, or allow {permission} in System Settings."
    )]
    ClipboardNotAllowed { permission: String },
    #[error(
        "Sneck cannot paste without {permission}. Use Copy, then press Command+V in the other app."
    )]
    PasteNotAllowed { permission: String },
    #[error(
        "Sneck does not read selected text from a terminal. Copy it there first, then run this again."
    )]
    SelectedInTerminal,
    #[error(
        "{app} runs as administrator, so Sneck cannot paste into it. Use Copy, then press Ctrl+V there."
    )]
    RunsAsAdministrator { app: String },
    #[error(
        "Another app is using the clipboard, so nothing was copied. Wait a moment, then use Copy again."
    )]
    ClipboardBusy,
    #[error(
        "The app you came from has closed, so nothing was pasted. Use Copy, then paste it where you like."
    )]
    AppClosed,
}

// Shared by actions 91 to 96, 99 and 100: choosing what to say.

/// Gives a number from 0 up to but not including the one it gets, all equally
/// likely, or nothing if the system has no random numbers.
pub type Chance<'a> = dyn FnMut(NonZeroU32) -> Option<u32> + 'a;

pub(super) fn draw(count: usize, chance: &mut Chance<'_>) -> Option<usize> {
    let count = NonZeroU32::new(u32::try_from(count).ok()?)?;
    Some((chance(count)? % count) as usize)
}

/// What to say under a result. None of it belongs in the copied or pasted text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Remarks {
    /// Facts the person needs. Show all of them.
    pub notices: Vec<String>,
    /// The joke, if there is one.
    pub line: Option<String>,
}

/// The lines that were shown so far. Keep one for each action for as long as
/// Sneck runs. It is never saved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shown {
    lines: HashSet<&'static str>,
    latest: Option<&'static str>,
}

impl Shown {
    /// The next line. One that fits this very result comes first, then a rare one
    /// about once in 40 runs, then the general ones. Nothing comes twice until
    /// all the general ones were shown, and never twice in a row, unless there is
    /// only one. Without random numbers it takes the next in line.
    pub(super) fn next(
        &mut self,
        fitting: &[&'static str],
        rare: &[&'static str],
        general: &[&'static str],
        chance: &mut Chance<'_>,
    ) -> Option<&'static str> {
        let mut skipped = None;
        if general.iter().all(|line| self.lines.contains(line)) {
            self.lines.clear();
            skipped = self.latest.filter(|_| general.len() > 1);
        }
        let new = |lines: &[&'static str]| -> Vec<_> {
            let new = lines.iter().copied();
            new.filter(|line| !self.lines.contains(line) && Some(*line) != skipped)
                .collect()
        };
        let mut left = new(fitting);
        if left.is_empty() && draw(40, chance) == Some(0) {
            left = new(rare);
        }
        if left.is_empty() {
            left = new(general);
        }
        let line = *left.get(draw(left.len(), chance).unwrap_or(0))?;
        self.lines.insert(line);
        self.latest = Some(line);
        Some(line)
    }

    /// One of a list that has no rare lines and no conditions.
    pub(super) fn next_of(
        &mut self,
        lines: &[&'static str],
        chance: &mut Chance<'_>,
    ) -> Option<&'static str> {
        self.next(&[], &[], lines, chance)
    }
}

/// The lines whose condition is true.
pub(super) fn that_fit(lines: &[(bool, &'static str)]) -> Vec<&'static str> {
    let fitting = lines.iter().filter(|(fits, _)| *fits);
    fitting.map(|(_, line)| *line).collect()
}

/// The same texts in the same order, but each only the first time.
pub(super) fn each_once(texts: impl IntoIterator<Item = impl Into<String>>) -> Vec<String> {
    let mut seen = HashSet::new();
    let texts = texts.into_iter().map(Into::into);
    texts
        .filter(|text: &String| seen.insert(text.clone()))
        .collect()
}

/// The notice about some characters, for one of them or for several.
pub(super) fn about(
    items: &[impl ToString],
    one: &'static str,
    several: &'static str,
) -> Option<String> {
    let notice = match items.len() {
        0 => return None,
        1 => one,
        _ => several,
    };
    let count = with_commas(items.len());
    Some(
        notice
            .replace("{n}", &count)
            .replace("{list}", &list(items)),
    )
}

/// Names each item. What would be invisible gets its number, a long list or a long
/// item is cut, and nothing in an item can turn the direction of the rest, because
/// this stands in one sentence.
fn list(items: &[impl ToString]) -> String {
    const MOST: usize = 20;
    const CUT: &str = "[...]";
    let mut names: Vec<String> = items
        .iter()
        .take(MOST)
        .map(|item| {
            let item = item.to_string();
            let mut name: String = item.chars().take(MOST).collect();
            if name.chars().all(is_invisible) {
                let numbers: Vec<_> = name
                    .chars()
                    .map(|c| format!("U+{:04X}", c as u32))
                    .collect();
                name = numbers.join(" ");
            }
            name.retain(|c| !turns_direction(c));
            if item.chars().nth(MOST).is_some() {
                name.push_str(CUT);
            }
            name
        })
        .collect();
    if items.len() > MOST {
        names.push(CUT.to_owned());
    }
    names.join(", ")
}

fn is_invisible(c: char) -> bool {
    c.is_control()
        || c.is_whitespace()
        || matches!(
            c,
            '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{e0000}'..='\u{e0fff}'
        )
}

fn turns_direction(c: char) -> bool {
    matches!(
        c,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

pub(super) fn with_commas(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.char_indices() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// Letters of every script. `char::is_alphabetic` also takes in vowel signs,
/// Roman numerals and letters in circles and boxes, some of which are emoji.
pub(super) fn is_letter(c: char) -> bool {
    c.is_alphabetic()
        && !c.is_numeric()
        && !is_combining_mark(c)
        && !matches!(c, '\u{2139}' | '\u{24b6}'..='\u{24e9}' | '\u{1f130}'..='\u{1f189}')
}

pub(super) fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

/// Every line with the break that ends it. A break at the very end belongs to
/// the last line and does not start another.
pub(super) fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(is_line_break).unwrap_or(rest.len());
        let (line, after) = rest.split_at(end);
        let length = match after.chars().next() {
            Some('\r') if after.starts_with("\r\n") => 2,
            Some(c) => c.len_utf8(),
            None => 0,
        };
        let (line_break, next) = after.split_at(length);
        rest = next;
        Some((line, line_break))
    })
}

pub(super) fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

#[cfg(test)]
pub(super) mod testing {
    use super::*;

    /// The same numbers for the same seed, always. This is SplitMix64.
    pub fn seeded(mut seed: u64) -> impl FnMut(NonZeroU32) -> Option<u32> {
        move |count| {
            seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut mixed = seed;
            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            u32::try_from((mixed ^ (mixed >> 31)) % u64::from(count.get())).ok()
        }
    }

    /// A system without random numbers.
    pub fn no_chance(_: NonZeroU32) -> Option<u32> {
        None
    }

    /// Random text made of the pieces that break things most often, of the given
    /// ones, and of any other characters.
    pub fn odd_text(own: &[&str], chance: &mut Chance<'_>) -> String {
        const ODD: [&str; 40] = [
            "a",
            "I",
            "n",
            "u",
            "o",
            "Z",
            "7",
            ".",
            "-",
            "/",
            "'",
            "\u{2019}",
            "{n}",
            "{list}",
            " ",
            "  ",
            "\t",
            "\n",
            "\r",
            "\r\n",
            "\u{2028}",
            "\u{a0}",
            "\u{0}",
            "\u{301}",
            "\u{323}",
            "e\u{301}",
            "\u{df}",
            "\u{130}",
            "\u{3a3}",
            "\u{200b}",
            "\u{200c}",
            "\u{200d}",
            "\u{600}",
            "\u{202e}",
            "\u{5e9}\u{5dc}",
            "\u{915}\u{94d}\u{937}",
            "\u{1f1e8}\u{1f1ed}",
            "\u{1f1e8}",
            "\u{1f469}\u{1f3fd}\u{200d}\u{1f680}",
            "\u{2764}\u{fe0f}",
        ];
        let mut pick = |count: usize| draw(count, chance).unwrap_or(0);
        let length = pick(24);
        (0..length)
            .map(|_| match pick(8) {
                0 => char::from_u32(pick(0x11_0000) as u32).map_or_else(String::new, String::from),
                1..=3 if !own.is_empty() => own[pick(own.len())].to_owned(),
                _ => ODD[pick(ODD.len())].to_owned(),
            })
            .collect()
    }

    /// The writing rules for everything a person sees.
    pub fn assert_well_written(texts: &[&str]) {
        for text in texts {
            assert!(!text.is_empty() && text.trim() == *text, "{text:?}");
            let banned = |c| matches!(c, ';' | '!' | '\u{2012}'..='\u{201f}');
            assert!(!text.contains(banned), "{text}");
            assert!(!text.contains("  "), "{text}");
            let small = text.to_lowercase();
            for name in [
                "pomodoro",
                "magic 8",
                "typeracer",
                "zalgo",
                "spongebob",
                "diceware",
            ] {
                assert!(!small.contains(name), "{text}");
            }
            for british in ["way up", "same again", "damp", "streets away"] {
                assert!(!small.contains(british), "{text}");
            }
            // These jokes were told in too many actions.
            for worn in [
                "was not consulted",
                "was consulted",
                "asked not to be",
                "asked to be left out",
            ] {
                assert!(!small.contains(worn), "{text}");
            }
        }
    }

    /// Shows lines until `count` different ones came, and fails if one repeats.
    pub fn assert_all_come_once(count: usize, mut next: impl FnMut() -> String) {
        let first: HashSet<String> = (0..count).map(|_| next()).collect();
        assert_eq!(first.len(), count, "{first:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    fn sarcastic(text: &str) -> String {
        make_sarcastic(text).unwrap().text
    }

    #[test]
    fn the_example_of_the_spec() {
        assert_eq!(
            sarcastic("I don't have 2 minutes, OK?"),
            "i dOn'T hAvE 2 mInUtEs, oK?"
        );
        assert_eq!(sarcastic("Like this"), "lIkE tHiS");
    }

    #[test]
    fn only_spaces_start_a_word() {
        assert_eq!(sarcastic("well-known don't"), "wElL-kNoWn dOn'T");
        assert_eq!(sarcastic("DON\u{2019}T"), "dOn\u{2019}T");
        assert_eq!(sarcastic("a1b2c"), "a1B2c");
        assert_eq!(
            sarcastic("ab\tab\r\nab\n\nab  ab\u{2028}ab "),
            "aB\taB\r\naB\n\naB  aB\u{2028}aB "
        );
    }

    #[test]
    fn letters_with_a_longer_form_stay_and_do_not_count() {
        assert_eq!(sarcastic("stra\u{df}e"), "sTrA\u{df}e");
        // The capital sharp s has a small form of one character.
        let capital = make_sarcastic("STRA\u{1e9e}E A\u{1e9e}").unwrap();
        assert_eq!(capital.text, "sTrA\u{df}e a\u{df}");
        assert_eq!((capital.raised, capital.left_alone.len()), (2, 0));
        assert_eq!(sarcastic("\u{130}zmir"), "\u{130}zMiR");
        let result = make_sarcastic("stra\u{df}e, Ma\u{df}e, \u{130}zmir").unwrap();
        assert_eq!(result.left_alone, ['\u{df}', '\u{130}']);
        assert_eq!(
            result
                .remarks(&mut Shown::default(), &mut seeded(1))
                .notices,
            [
                "2 letters were left alone, because their other size needs more than one character: \u{df}, \u{130}"
            ]
        );
    }

    #[test]
    fn letters_outside_english() {
        assert_eq!(
            sarcastic("\u{e9}t\u{e9} d\u{2019}\u{c9}t\u{e9}"),
            "\u{e9}T\u{e9} d\u{2019}\u{c9}t\u{c9}"
        );
        // An accent of its own character goes along with its letter.
        assert_eq!(sarcastic("e\u{301}te\u{301}"), "e\u{301}Te\u{301}");
        assert_eq!(
            sarcastic("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"),
            "\u{43f}\u{420}\u{438}\u{412}\u{435}\u{422}"
        );
        // The capital sigma is small at the end of a word in two ways.
        assert_eq!(
            sarcastic("\u{39f}\u{394}\u{39f}\u{3a3} \u{3a3}\u{391}\u{3a3}."),
            "\u{3bf}\u{394}\u{3bf}\u{3a3} \u{3c3}\u{391}\u{3c2}."
        );
        // Letters without capitals do not count.
        assert_eq!(sarcastic("\u{65e5}\u{672c}ab"), "\u{65e5}\u{672c}aB");
    }

    #[test]
    fn emoji_and_other_signs_stay() {
        // The boxed letters and the circled M are emoji, and the last is a numeral.
        for sign in [
            "\u{1f170}\u{fe0f}",
            "\u{24c2}\u{fe0f}",
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            "\u{2139}\u{fe0f}",
            "\u{2167}",
        ] {
            assert_eq!(sarcastic(&format!("ab{sign}cd")), format!("aB{sign}cD"));
            assert_eq!(make_sarcastic(sign), Err(SarcasmError::NothingToChange));
        }
    }

    #[test]
    fn nothing_to_change() {
        for text in [
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
            "\u{65e5}\u{672c}\u{8a9e}",
            "123, 4.",
            "\u{df}",
        ] {
            let error = make_sarcastic(text).unwrap_err();
            assert_eq!(error.title(), Some("Nothing to change"));
        }
        for text in ["", " \n\t"] {
            assert_eq!(make_sarcastic(text), Err(SarcasmError::Empty));
        }
    }

    #[test]
    fn too_much_text_is_refused() {
        let text = "a".repeat(MAX_BYTES);
        assert!(make_sarcastic(&text).is_ok());
        assert_eq!(make_sarcastic(&(text + "a")), Err(SarcasmError::TooLong));
    }

    #[test]
    fn a_second_run_changes_nothing_and_only_sizes_change() {
        let mut chance = seeded(91);
        for _ in 0..20_000 {
            let text = odd_text(
                &[
                    "Stra\u{df}e",
                    "\u{39f}\u{3a3}",
                    "\u{1c5}",
                    "DON'T",
                    "\u{b5}m",
                ],
                &mut chance,
            );
            let Ok(result) = make_sarcastic(&text) else {
                continue;
            };
            assert_eq!(sarcastic(&result.text), result.text, "{text:?}");
            assert_eq!(result.text.chars().count(), text.chars().count());
            let same = |a: char, b: char| {
                a == b
                    || a.to_lowercase().eq(b.to_lowercase())
                    || a.to_uppercase().eq(b.to_uppercase())
            };
            assert!(
                text.chars()
                    .zip(result.text.chars())
                    .all(|(a, b)| same(a, b)),
                "{text:?}"
            );
        }
        for letter in ('\0'..=char::MAX).filter(|c| !matches!(sizes(*c), Sizes::One)) {
            let word = format!("{letter}a{letter}{letter}a{letter}");
            if let Ok(result) = make_sarcastic(&word) {
                assert_eq!(sarcastic(&result.text), result.text, "{letter:?}");
            }
        }
    }

    #[test]
    fn the_count_and_the_notices() {
        let remarks = |text| {
            let mut all = Vec::new();
            for seed in 0..600 {
                let result = make_sarcastic(text).unwrap();
                all.push(result.remarks(&mut Shown::default(), &mut seeded(seed)));
            }
            all
        };
        let has = |text, line: &str| {
            remarks(text)
                .iter()
                .any(|r| r.line.as_deref() == Some(line))
        };
        assert!(has("ab", RAISED_ONE));
        assert!(has(
            "four score",
            "4 letters were raised. None had applied."
        ));
        assert!(has("ab", CAPITAL_ASKED) && has("ab", STARTS_SMALL));
        // The sharp s takes no turn, so the a is small and there is no capital.
        for line in [
            CAPITAL_ASKED,
            STARTS_SMALL,
            RAISED_ONE,
            "0 letters were raised. None had applied.",
        ] {
            assert!(!has("\u{df}a", line), "{line}");
        }
        assert!(
            remarks("i")
                .iter()
                .all(|r| r.line.as_deref() == Some(HAS_SHORT_WORD))
        );
        assert!(
            remarks("room 7")
                .iter()
                .all(|r| r.line.as_deref() == Some(HAS_NUMBER))
        );
        for text in [
            "see https://example.com/a",
            "my_name",
            "`ls`",
            "me@example.com",
            "private Customer customer;",
            "return money + price;",
        ] {
            assert_eq!(remarks(text)[0].notices, [LINKS_MAY_BREAK], "{text}");
        }
        for text in [
            "and/or",
            "e.g. 3.5 (or 7:30pm)",
            "wait... what",
            "he/she/they",
            "I love you;",
            "Time = money",
            "child(ren) are",
            "money[1]",
            "done.Please",
            "Hello:world",
            "Thanks!--my boss",
        ] {
            assert_eq!(remarks(text)[0].notices, [""; 0], "{text}");
        }
    }

    #[test]
    fn lines_do_not_repeat() {
        let result = make_sarcastic("Hello there").unwrap();
        let mut shown = Shown::default();
        let mut chance = seeded(3);
        assert_all_come_once(LINES.len() + 2, || {
            result.remarks(&mut shown, &mut chance).line.unwrap()
        });
        let mut latest = String::new();
        let mut seen = HashSet::new();
        for _ in 0..2_000 {
            let line = result.remarks(&mut shown, &mut chance).line.unwrap();
            assert_ne!(line, latest);
            seen.insert(line.clone());
            latest = line;
        }
        assert_eq!(seen.len(), LINES.len() + 2 + RARE.len() + 1);
    }

    #[test]
    fn a_line_that_fits_comes_first_and_then_makes_room() {
        let mut shown = Shown::default();
        let mut next = || {
            shown.next(&["x", "y"], &["r"], &["1", "2", "3"], &mut |n| {
                Some(n.get() - 1)
            })
        };
        let order: Vec<_> = (0..10).map(|_| next().unwrap()).collect();
        assert_eq!(order, ["y", "x", "3", "2", "1", "y", "x", "3", "2", "1"]);
        assert_eq!(
            Shown::default().next(&[], &["r"], &["1"], &mut |_| Some(0)),
            Some("r")
        );
        assert_eq!(Shown::default().next(&[], &[], &[], &mut no_chance), None);
        let mut one = Shown::default();
        assert_eq!(one.next_of(&["1"], &mut no_chance), Some("1"));
        assert_eq!(one.next_of(&["1"], &mut no_chance), Some("1"));
    }

    #[test]
    fn helpers() {
        assert_eq!(
            ["0", "999", "1,000", "1,234,567"],
            [0, 999, 1_000, 1_234_567]
                .map(with_commas)
                .each_ref()
                .map(String::as_str)
        );
        let split = |text| lines(text).collect::<Vec<_>>();
        assert_eq!(
            split("a\r\nb\r\rc\n"),
            [("a", "\r\n"), ("b", "\r"), ("", "\r"), ("c", "\n")]
        );
        assert_eq!(split(""), []);
        assert_eq!(
            list(&["a", "\u{200b}", "\0", "\u{65e5}"]),
            "a, U+200B, U+0000, \u{65e5}"
        );
        assert_eq!(list(&["a\u{202e}b", "\u{202e}"]), "ab, U+202E");
        assert_eq!(list(&["a".repeat(21)]), format!("{}[...]", "a".repeat(20)));
        assert_eq!(list(&(0..21).collect::<Vec<_>>()).matches(", ").count(), 20);
    }

    #[test]
    fn everything_is_well_written() {
        assert_well_written(&LINES);
        assert_well_written(&RARE);
        assert_well_written(&[
            HINT,
            COPIED,
            RAISED,
            RAISED_ONE,
            STARTS_SMALL,
            HAS_NUMBER,
            HAS_SHORT_WORD,
            CAPITAL_ASKED,
            LINKS_MAY_BREAK,
            ONE_LEFT_ALONE,
            LEFT_ALONE,
        ]);
        let permission = || "Accessibility".to_owned();
        let errors = [
            HandoverError::NoTextOnClipboard,
            HandoverError::SelectionNotAllowed {
                permission: permission(),
            },
            HandoverError::ClipboardNotAllowed {
                permission: "Clipboard".to_owned(),
            },
            HandoverError::PasteNotAllowed {
                permission: permission(),
            },
            HandoverError::SelectedInTerminal,
            HandoverError::RunsAsAdministrator {
                app: "Notepad".to_owned(),
            },
            HandoverError::ClipboardBusy,
            HandoverError::AppClosed,
        ];
        for error in errors {
            assert_well_written(&[&error.to_string()]);
        }
        for error in [
            SarcasmError::Empty,
            SarcasmError::TooLong,
            SarcasmError::NothingToChange,
        ] {
            assert_well_written(&[&error.to_string()]);
            assert_well_written(error.title().as_slice());
        }
        for source in [Source::Typed, Source::Selection, Source::Clipboard] {
            assert_well_written(&[source.label()]);
        }
    }
}
