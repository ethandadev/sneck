//! Action 95: Curse this text.

use std::sync::LazyLock;

use thiserror::Error;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::{canonical_combining_class, is_combining_mark};
use unicode_segmentation::UnicodeSegmentation;

use super::a091_make_text_sarcastic::{
    Chance, Remarks, Shown, TYPE_SOMETHING, draw, is_letter, that_fit, with_commas,
};

pub const HINT: &str = "Type something that was fine until now";
pub const COPIED: &str = "Copied, accents and all.";
/// Picks other accents for the same text.
pub const AGAIN: &str = "Curse it differently";

/// The longest text, in characters as a person counts them, so that a cursed text
/// is as long as it was before.
pub const LONGEST_TEXT: usize = 2_000;

const COUNT: &str = "{n} accents were added. None were needed.";
const LINES: [&str; 14] = [
    "The text now needs more headroom.",
    "Structurally, these are still words.",
    "The additions above the letters have no permit.",
    "The lines above and below have been warned.",
    "The draft is coming from the vowels.",
    "The water stain was already there.",
    "The curse is decorative and has no other powers.",
    "Nothing is wrong with your screen.",
    "The font was not designed for this. It is managing.",
    "Please do not lean anything against the consonants.",
    "The text has settled, mostly upward.",
    "The laminator made something like this once.",
    "Do not read it aloud near the printer.",
    "The stapler has been moved, as a courtesy.",
];
const DRAFT: &str = "A draft was let in. Nothing has moved yet.";
const CREAKS: &str = "It creaks when read quickly.";
const LOAD_LIMIT: &str = "The load limit is 8 accents a letter. It was reached, not passed.";
const CLOSED: &str = "The building is closed. The words were already inside.";
const NO_DOT: &str = "The letter i can no longer find its dot.";
const REST_WATCHED: &str = "Only the letters were cursed. The rest watched.";
const SPACE_MOVED: &str = "Something moved between two words. It was the space.";
const RARE: [&str; 3] = [
    "The basement of this text has been locked. It had no basement.",
    "This line is not haunted. It is only nearby.",
    "The letters have started to hold meetings.",
];

const KEEP_THE_ORIGINAL: &str = "Some apps cut off tall accents or draw them badly. This action does not lift curses, so keep the original.";
const ONE_FULL: &str = "1 letter was already full and was left alone.";
const SEVERAL_FULL: &str = "{n} letters were already full and were left alone.";
const ALL_FULL: &str = "Every letter already has {limit} accents or more, so nothing was added.";

/// The accents that stand above or below a letter, without those that Unicode
/// replaces with others. There are 85.
static ACCENTS: LazyLock<Vec<char>> = LazyLock::new(|| {
    let marks = '\u{300}'..='\u{36f}';
    marks
        .filter(|c| {
            matches!(canonical_combining_class(*c), 220 | 230)
                && !matches!(c, '\u{340}'..='\u{344}')
        })
        .collect()
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    Drafty,
    Creaking,
    Condemned,
}

impl Strength {
    pub const ALL: [Self; 3] = [Self::Drafty, Self::Creaking, Self::Condemned];

    /// How many accents every letter has in the end, with the ones it came with.
    pub fn limit(self) -> usize {
        match self {
            Self::Drafty => 2,
            Self::Creaking => 4,
            Self::Condemned => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Drafty => "Drafty, up to 2 accents a letter",
            Self::Creaking => "Creaking, up to 4 accents a letter",
            Self::Condemned => "Condemned, up to 8 accents a letter",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CurseError {
    #[error("{}", TYPE_SOMETHING)]
    Empty,
    #[error(
        "Only letters can be cursed. Digits, emoji and punctuation are left alone. Add a word."
    )]
    NothingToCurse,
    #[error(
        "This text has {count} characters and the limit is 2,000. Nothing was changed. Shorten it and try again."
    )]
    TooLong { count: String },
}

impl CurseError {
    /// Shown first, with the text of the error under it. A text that is too long
    /// has none.
    pub fn title(&self) -> Option<&'static str> {
        match self {
            Self::Empty => Some("Nothing here is cursed yet"),
            Self::NothingToCurse => Some("Nothing to curse"),
            Self::TooLong { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursed {
    pub text: String,
    /// How many accents were added in all.
    pub added: usize,
    /// How many letters had enough accents already.
    pub full: usize,
    strength: Strength,
    /// A letter came with more accents than the limit.
    beyond_limit: bool,
    lost_dot: bool,
    has_others: bool,
    has_words: bool,
}

/// Adds random accents to every letter until it has as many as the strength
/// allows. A second run at the same strength changes nothing.
pub fn curse(
    text: &str,
    strength: Strength,
    chance: &mut Chance<'_>,
) -> Result<Cursed, CurseError> {
    if text.trim().is_empty() {
        return Err(CurseError::Empty);
    }
    let count = text.graphemes(true).count();
    if count > LONGEST_TEXT {
        let count = with_commas(count);
        return Err(CurseError::TooLong { count });
    }
    let mut result = Cursed {
        text: String::with_capacity(text.len() + count * strength.limit() * 2),
        added: 0,
        full: 0,
        strength,
        beyond_limit: false,
        lost_dot: false,
        has_others: false,
        has_words: text.split_whitespace().nth(1).is_some(),
    };
    let mut letters = 0;
    for cluster in text.graphemes(true) {
        if !cluster.contains(is_letter) {
            result.has_others |= !cluster.chars().all(char::is_whitespace);
            result.text.push_str(cluster);
            continue;
        }
        letters += 1;
        let accents = cluster.nfd().filter(|c| is_combining_mark(*c)).count();
        let missing = strength.limit().saturating_sub(accents);
        result.full += usize::from(missing == 0);
        result.beyond_limit |= accents > strength.limit();
        // An accent after one of these joiners has crashed a system before.
        let end = cluster.find(['\u{200c}', '\u{200d}']);
        let (letter, joiner) = cluster.split_at(end.unwrap_or(cluster.len()));
        result.text.push_str(letter);
        for _ in 0..missing {
            // Without random numbers the accents take turns.
            let at = draw(ACCENTS.len(), chance).unwrap_or(result.added % ACCENTS.len());
            let accent = ACCENTS[at];
            result.text.push(accent);
            result.added += 1;
            result.lost_dot |= letter.starts_with('i') && canonical_combining_class(accent) == 230;
        }
        result.text.push_str(joiner);
    }
    if letters == 0 {
        return Err(CurseError::NothingToCurse);
    }
    Ok(result)
}

impl Cursed {
    pub fn remarks(&self, shown: &mut Shown, chance: &mut Chance<'_>) -> Remarks {
        if self.added == 0 {
            let limit = self.strength.limit().to_string();
            return Remarks {
                notices: vec![ALL_FULL.replace("{limit}", &limit)],
                line: None,
            };
        }
        let mut notices = vec![KEEP_THE_ORIGINAL.to_owned()];
        match self.full {
            0 => {}
            1 => notices.push(ONE_FULL.to_owned()),
            full => notices.push(SEVERAL_FULL.replace("{n}", &with_commas(full))),
        }

        let fitting = that_fit(&[
            (self.strength == Strength::Drafty, DRAFT),
            (self.strength == Strength::Creaking, CREAKS),
            (
                self.strength == Strength::Condemned && !self.beyond_limit,
                LOAD_LIMIT,
            ),
            (self.strength == Strength::Condemned, CLOSED),
            (self.lost_dot, NO_DOT),
            (self.has_others, REST_WATCHED),
        ]);
        let mut rare = RARE.to_vec();
        rare.extend(that_fit(&[(self.has_words, SPACE_MOVED)]));
        let mut lines = LINES.to_vec();
        lines.extend(that_fit(&[(self.added > 1, COUNT)]));
        let line = shown.next(&fitting, &rare, &lines, chance);
        Remarks {
            notices,
            line: line.map(|line| line.replace("{n}", &with_commas(self.added))),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::a091_make_text_sarcastic::testing::*;
    use super::*;

    fn cursed(text: &str) -> Cursed {
        curse(text, Strength::Condemned, &mut seeded(95)).unwrap()
    }

    fn accents(cluster: &str) -> usize {
        cluster.nfd().filter(|c| is_combining_mark(*c)).count()
    }

    #[test]
    fn the_example_of_the_spec() {
        let acute = ACCENTS.iter().position(|c| *c == '\u{301}').unwrap();
        let mut always_acute = |_| u32::try_from(acute).ok();
        let eight = "\u{301}".repeat(8);
        let result = curse("Boo!", Strength::Condemned, &mut always_acute).unwrap();
        assert_eq!(result.text, format!("B{eight}o{eight}o{eight}!"));
        assert_eq!((result.text.chars().count(), result.text.len()), (28, 52));
        let again = curse(&result.text, Strength::Condemned, &mut always_acute).unwrap();
        assert_eq!((again.text, again.added), (result.text, 0));
        let much = format!("a{}", "\u{301}".repeat(15));
        assert_eq!(cursed(&much).text, much);
    }

    #[test]
    fn the_accents() {
        assert_eq!(ACCENTS.len(), 85);
        // None of them is replaced with others, so the count stays the same.
        assert!(ACCENTS.iter().all(|c| c.nfd().eq([*c])));
        // All of them come up, about equally often.
        let result = cursed(&"a".repeat(2_000));
        for accent in ACCENTS.iter() {
            let count = result.text.matches(*accent).count();
            assert!((120..=260).contains(&count), "{count}");
        }
    }

    #[test]
    fn accents_that_came_with_a_letter_count() {
        for (letter, added) in [
            ("a", 8),
            ("\u{1ebf}", 6),
            ("e\u{302}\u{301}", 6),
            ("\u{1ebf}\u{323}", 5),
        ] {
            let result = cursed(letter);
            assert_eq!(result.added, added, "{letter}");
            assert!(result.text.starts_with(letter));
            assert_eq!(accents(&result.text), 8);
        }
    }

    #[test]
    fn letters_of_other_scripts() {
        // One Korean syllable from three parts, a Hindi pair, a Thai letter with its
        // vowel and tone, and a Hebrew letter with a point: one letter each.
        for letter in [
            "\u{d55c}",
            "\u{1112}\u{1161}\u{11ab}",
            "\u{915}\u{94d}\u{937}",
            "\u{e01}\u{e33}",
            "\u{e17}\u{e35}\u{e48}",
            "\u{5e9}\u{5c1}",
            "\u{4e2d}",
            "\u{df}",
        ] {
            let result = cursed(letter);
            assert!(result.text.starts_with(letter), "{letter}");
            assert_eq!(result.text.graphemes(true).count(), 1);
            assert_eq!(accents(&result.text), 8, "{letter}");
        }
    }

    #[test]
    fn accents_come_before_a_joiner() {
        // A Persian word with the character that keeps two letters apart.
        let result = cursed("\u{645}\u{6cc}\u{200c}\u{634}");
        assert_eq!(result.added, 24);
        for joiner in ['\u{200c}', '\u{200d}'] {
            let result = cursed(&format!("a{joiner}b"));
            let after = result.text.split_once(joiner).unwrap().1;
            assert!(after.starts_with('b'));
            assert_eq!(result.added, 16);
        }
    }

    #[test]
    fn everything_but_letters_stays() {
        for text in [
            "123, 4!",
            "\u{1f600}",
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            "\u{1f1e8}\u{1f1ed}",
            "1\u{fe0f}\u{20e3}",
            "\u{1f170}\u{fe0f}",
            "\u{24c2}\u{fe0f}",
            "\u{2139}\u{fe0f}",
            "\u{2122}",
        ] {
            let error = curse(text, Strength::Condemned, &mut no_chance).unwrap_err();
            assert_eq!(error, CurseError::NothingToCurse, "{text}");
            assert!(cursed(&format!("a{text}")).text.ends_with(text));
        }
        assert_eq!(
            curse("\n ", Strength::Drafty, &mut no_chance),
            Err(CurseError::Empty)
        );
    }

    #[test]
    fn long_text_is_refused() {
        assert!(curse(&"a".repeat(2_000), Strength::Condemned, &mut no_chance).is_ok());
        assert_eq!(
            curse(&"a".repeat(12_345), Strength::Condemned, &mut no_chance)
                .unwrap_err()
                .to_string(),
            "This text has 12,345 characters and the limit is 2,000. Nothing was changed. Shorten it and try again."
        );
        // A cursed text of the full length is not too long.
        let full = cursed(&"a".repeat(2_000));
        assert_eq!(cursed(&full.text).added, 0);
        // One letter with a million accents is one character.
        let tower = format!("a{}", "\u{301}".repeat(1_000_000));
        assert_eq!(cursed(&tower).text, tower);
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let mut chance = seeded(9_595);
        let own = [
            "a",
            "i",
            "\u{1ebf}",
            "\u{301}",
            "\u{316}",
            "\u{e01}\u{e33}",
            "\u{1112}",
            "\u{1161}",
            "\u{94d}",
            "\u{915}",
        ];
        for _ in 0..20_000 {
            let text = odd_text(&own, &mut chance);
            for strength in Strength::ALL {
                let Ok(once) = curse(&text, strength, &mut chance) else {
                    continue;
                };
                let twice = curse(&once.text, strength, &mut chance).unwrap();
                assert_eq!((&twice.text, twice.added), (&once.text, 0), "{text:?}");
                let pairs = text.graphemes(true).zip(once.text.graphemes(true));
                assert_eq!(
                    text.graphemes(true).count(),
                    once.text.graphemes(true).count(),
                    "{text:?}"
                );
                for (before, after) in pairs {
                    if before.contains(is_letter) {
                        assert_eq!(accents(after), accents(before).max(strength.limit()));
                    } else {
                        assert_eq!(before, after);
                    }
                }
            }
        }
    }

    #[test]
    fn it_works_without_random_numbers() {
        let result = curse("Boo!", Strength::Condemned, &mut no_chance).unwrap();
        let different: HashSet<_> = result.text.chars().collect();
        assert_eq!(different.len(), 24 + 3);
    }

    #[test]
    fn the_lines_fit_the_result() {
        let lines = |text: &str, strength| -> HashSet<String> {
            let one = |seed| {
                let result = curse(text, strength, &mut seeded(seed)).unwrap();
                result
                    .remarks(&mut Shown::default(), &mut seeded(seed))
                    .line
            };
            (0..200).filter_map(one).collect()
        };
        let all = |lines: &[&str]| {
            lines
                .iter()
                .map(|line| (*line).to_owned())
                .collect::<HashSet<_>>()
        };
        assert_eq!(lines("a", Strength::Drafty), all(&[DRAFT]));
        assert_eq!(lines("a", Strength::Creaking), all(&[CREAKS]));
        assert_eq!(lines("a", Strength::Condemned), all(&[LOAD_LIMIT, CLOSED]));
        assert_eq!(
            lines("i7", Strength::Condemned),
            all(&[LOAD_LIMIT, CLOSED, NO_DOT, REST_WATCHED])
        );
        let beyond = format!("ba{}", "\u{301}".repeat(9));
        assert_eq!(lines(&beyond, Strength::Condemned), all(&[CLOSED]));
        // After the lines that fit come the others.
        let result = cursed("ab");
        let mut shown = Shown::default();
        let mut chance = seeded(4);
        let mut seen = Vec::new();
        assert_all_come_once(2 + LINES.len() + 1, || {
            seen.push(result.remarks(&mut shown, &mut chance).line.unwrap());
            seen[seen.len() - 1].clone()
        });
        assert!(seen.contains(&"16 accents were added. None were needed.".to_owned()));
    }

    #[test]
    fn the_notices() {
        let notices = |text: &str, strength| {
            let result = curse(text, strength, &mut seeded(1)).unwrap();
            result
                .remarks(&mut Shown::default(), &mut seeded(1))
                .notices
        };
        assert_eq!(notices("ab", Strength::Drafty), [KEEP_THE_ORIGINAL]);
        // Other actions can remove accents, so this one speaks for itself only.
        assert!(!KEEP_THE_ORIGINAL.contains("cannot"));
        assert_eq!(
            notices("a\u{1ebf}", Strength::Drafty),
            [KEEP_THE_ORIGINAL, ONE_FULL]
        );
        assert_eq!(
            notices("a\u{1ebf}\u{1ebf}", Strength::Drafty)[1],
            "2 letters were already full and were left alone."
        );
        let full = cursed("ab").text;
        assert_eq!(
            notices(&full, Strength::Creaking),
            ["Every letter already has 4 accents or more, so nothing was added."]
        );
    }

    #[test]
    fn everything_is_well_written() {
        assert_well_written(&LINES);
        assert_well_written(&RARE);
        assert_well_written(&[
            HINT,
            COPIED,
            AGAIN,
            COUNT,
            DRAFT,
            CREAKS,
            LOAD_LIMIT,
            CLOSED,
            NO_DOT,
            REST_WATCHED,
            SPACE_MOVED,
            KEEP_THE_ORIGINAL,
            ONE_FULL,
            SEVERAL_FULL,
            ALL_FULL,
        ]);
        assert_well_written(&Strength::ALL.map(Strength::label));
        for error in [
            CurseError::Empty,
            CurseError::NothingToCurse,
            CurseError::TooLong {
                count: "2,001".to_owned(),
            },
        ] {
            assert_well_written(&[&error.to_string()]);
            assert_well_written(error.title().as_slice());
        }
    }
}
