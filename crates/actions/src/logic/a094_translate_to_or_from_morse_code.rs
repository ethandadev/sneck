//! Action 94: Translate to or from Morse code.
//!
//! The codes, the spacing and the lengths are those of Recommendation ITU-R
//! M.1677-1 (10/2009), International Morse code.

use std::f64::consts::PI;

use thiserror::Error;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use super::a091_make_text_sarcastic::{
    Chance, MAX_BYTES, Remarks, Shown, TOO_LONG, TYPE_SOMETHING, about, each_once, lines, that_fit,
    with_commas,
};

pub const HINT: &str = "Type words, or dots and dashes";
pub const COPIED: &str = "Copied, gaps included.";
pub const SWAP_DIRECTION: &str = "Swap direction";
pub const PLAY: &str = "Play beeps";
pub const STOP: &str = "Stop beeps";
pub const PLAYING: &str = "Playing. Esc stops it.";
/// Show it once, the first time a result has a slash in it.
pub const SLASH_HINT: &str = "The slash between words is a common habit, not part of the standard.";

/// Stands for a group of signals that is no letter.
const UNKNOWN: &str = "[unknown]";

const COUNT: &str = "{d} dots and {m} dashes. No spares were used.";
const TO_MORSE: [&str; 7] = [
    "The letter e is one dot. Zero is five dashes. Prices follow demand.",
    "The three-hole punch can manage the letter S and nothing else.",
    "The elevator bell is still on the letter E.",
    "The radiator sends something similar every winter.",
    "This can be sent with a doorbell, given time.",
    "Can be read aloud on a filing cabinet with one knuckle.",
    "Reading it back is left to the other end.",
];
const GAPS: &str = "The gaps are part of the message. Please do not fill them.";
const TWO_SIGNALS: &str = "Two signals do all the work here. It has gone well so far.";
const STAPLER: &str = "The stapler knows only the dashes.";
const HYPHEN: &str = "The hyphen has never been this busy.";
const NOTHING_LOST: &str = "The words are safe. They have been taken apart for transport.";
const ONE_SIGNAL: &str = "All one signal. The other had the day off.";
const QUESTION_MARK: &str = "A question mark is six signals long. Ask sparingly.";
const COMMA: &str = "A comma takes six signals, which is a long way to pause.";
const SOS: &str = "This shows the signal and can play it. It does not call anyone.";
/// Only if every group was a letter.
const ALL_KNOWN: [&str; 3] = [
    "Put back together. Every part was used.",
    "Received and understood, at least by the table.",
    "The sender counted correctly. Please pass that on.",
];
const IT_WAS_THE_GAPS: &str = "It was the gaps that gave it away.";
const IN_THERE: &str = "The message was in there the whole time.";
const PLAIN_WORDS: &str = "Plain words, found under two layers of punctuation.";
const CAPITALS: &str = "The capitals are not shouting. The code comes in one size.";
const DOTS: &str = "The dots can be reused.";
const RARE: [&str; 2] = [
    "A spare dot was found on the floor. It is not from this message.",
    "A lamp two blocks away blinked. It was only a lamp.",
];
const DASHES_ASKED: &str = "The dashes asked to be paid three times as much. They have a point.";

const COULD_BE_TEXT: &str = "This was read as Morse code. Swap direction if you meant plain text.";
const READ_AS: &str = "Read as: {code}";
const ONE_LEFT_OUT: &str = "1 character has no Morse code and was left out: {list}";
const LEFT_OUT: &str = "{n} characters have no Morse code and were left out: {list}";
const EXCLAMATION: &str = "There is no code for an exclamation mark. The message goes out calm.";
const AS_A_WORD: &str = "Write it as a word if it matters: and, dollars, percent.";
// The list stands last, because a period after it would look like one more dot.
const ONE_UNKNOWN: &str = "Check for a missing space. This group matches no letter: {list}";
const SEVERAL_UNKNOWN: &str = "Check for missing spaces. These {n} groups match no letter: {list}";
const WORDS_NOT_CODE: &str = "These are words, not Morse code. Swap direction to translate them.";
const SOS_AS_ONE_GROUP: &str = "This is SOS, sent as one group.";

const LENGTH: &str = "{s} seconds at 20 words a minute";
const OVER_60: &str = "{s} seconds in full. Beeps stop after 60.";
const SENT: [&str; 4] = [
    "Sent to this room only. No reply so far.",
    "Message delivered to the immediate furniture.",
    "The filing cabinet received it and will take no action.",
    "Nothing replied. The kettle considered it.",
];
const MOSTLY_PAUSES: &str = "The message is out. It was mostly pauses.";
const LAST_DOT: &str = "The last dot has landed.";
const LIMIT_REACHED: &str = "Stopped after 60 seconds. The rest is in the text above.";
const STOPPED: &str = "Stopped. The whole message is still above, in writing.";
const TROMBONE: &str =
    "The trombone needed the speaker, so the beeps stopped. One sound at a time.";

/// Section 1.1 of the recommendation, without the signals that stand for no
/// character. The multiplication sign is sent as the letter x (section 3.2). For
/// the division sign it has two codes, and the one of the slash is used here.
const CODES: [(char, &str); 50] = [
    ('A', ".-"),
    ('B', "-..."),
    ('C', "-.-."),
    ('D', "-.."),
    ('E', "."),
    ('\u{c9}', "..-.."),
    ('F', "..-."),
    ('G', "--."),
    ('H', "...."),
    ('I', ".."),
    ('J', ".---"),
    ('K', "-.-"),
    ('L', ".-.."),
    ('M', "--"),
    ('N', "-."),
    ('O', "---"),
    ('P', ".--."),
    ('Q', "--.-"),
    ('R', ".-."),
    ('S', "..."),
    ('T', "-"),
    ('U', "..-"),
    ('V', "...-"),
    ('W', ".--"),
    ('X', "-..-"),
    ('Y', "-.--"),
    ('Z', "--.."),
    ('1', ".----"),
    ('2', "..---"),
    ('3', "...--"),
    ('4', "....-"),
    ('5', "....."),
    ('6', "-...."),
    ('7', "--..."),
    ('8', "---.."),
    ('9', "----."),
    ('0', "-----"),
    ('.', ".-.-.-"),
    (',', "--..--"),
    (':', "---..."),
    ('?', "..--.."),
    ('\'', ".----."),
    ('-', "-....-"),
    ('/', "-..-."),
    ('(', "-.--."),
    (')', "-.--.-"),
    ('"', ".-..-."),
    ('=', "-...-"),
    ('+', ".-.-."),
    ('@', ".--.-."),
];
/// The call for help, sent without gaps between its letters.
const ONE_GROUP_SOS: &str = "...---...";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    ToMorse,
    ToText,
}

impl Direction {
    pub fn label(self) -> &'static str {
        match self {
            Self::ToMorse => "Text to Morse code",
            Self::ToText => "Morse code to text",
        }
    }

    pub fn swapped(self) -> Self {
        match self {
            Self::ToMorse => Self::ToText,
            Self::ToText => Self::ToMorse,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MorseError {
    #[error("{}", TYPE_SOMETHING)]
    Empty,
    #[error("{}", TOO_LONG)]
    TooLong,
    #[error(
        "None of these characters has a Morse code. Use letters from a to z, digits, a period, a comma or a question mark."
    )]
    NothingToSend,
}

impl MorseError {
    /// Shown first, with the text of the error under it. A text that is too long
    /// has none.
    pub fn title(self) -> Option<&'static str> {
        match self {
            Self::Empty => Some("The line is open and quiet"),
            Self::TooLong => None,
            Self::NothingToSend => Some("Nothing to send"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    pub direction: Direction,
    pub text: String,
    /// The message in dots and dashes, which is the text itself if that was asked
    /// for. The beeps play it.
    pub code: String,
    /// Characters without a code, each once. They are missing from the text.
    pub left_out: Vec<String>,
    /// Groups of signals that are no letter, each once.
    pub unknown: Vec<String>,
    /// How many groups of signals became a letter.
    decoded: usize,
    /// More groups are words than Morse code.
    is_words: bool,
    has_one_group_sos: bool,
    /// Dots and dashes of another shape were typed, as word processors make them.
    other_shapes: bool,
    /// Nobody chose the direction, and the input could be meant as plain text.
    could_be_text: bool,
    is_sos: bool,
}

/// Translates in the given direction. Without one, input made only of dots,
/// dashes, slashes, spaces and line breaks is read as Morse code.
pub fn translate(text: &str, direction: Option<Direction>) -> Result<Translation, MorseError> {
    if text.len() > MAX_BYTES {
        return Err(MorseError::TooLong);
    }
    if text.trim().is_empty() {
        return Err(MorseError::Empty);
    }
    // What nobody can see has no say in what the rest looks like.
    let visible: String = text.chars().filter(|c| !is_invisible(*c)).collect();
    let all_code = |c: char| signals(c).is_some() || c == '/' || c.is_whitespace();
    let has_signals = visible.contains(|c| signals(c).is_some());
    let looks_like_code = has_signals && visible.chars().all(all_code);
    let detected = if looks_like_code {
        Direction::ToText
    } else {
        Direction::ToMorse
    };
    match direction.unwrap_or(detected) {
        Direction::ToMorse => to_morse(text),
        Direction::ToText => Ok(Translation {
            could_be_text: direction.is_none() && visible.split_whitespace().nth(1).is_none(),
            ..to_text(&visible)?
        }),
    }
}

fn to_morse(text: &str) -> Result<Translation, MorseError> {
    // The sign for seconds is the one for minutes, sent twice (section 3.5).
    let text = text.replace('\u{2033}', "\u{2032}\u{2032}");
    let mut code = String::with_capacity(text.len() * 4);
    let mut left_out = Vec::new();
    for (line, line_break) in lines(&text) {
        let mut gap = "";
        for word in line.split_whitespace() {
            for cluster in word.graphemes(true) {
                if let Some(signals) = code_of(cluster) {
                    code.push_str(gap);
                    code.push_str(signals);
                    gap = " ";
                } else {
                    left_out.push(cluster);
                }
            }
            if !gap.is_empty() {
                gap = " / ";
            }
        }
        code.push_str(line_break);
    }
    if code.trim().is_empty() {
        return Err(MorseError::NothingToSend);
    }
    Ok(Translation {
        direction: Direction::ToMorse,
        is_sos: has_sos(&text),
        text: code.clone(),
        code,
        left_out: each_once(left_out),
        unknown: Vec::new(),
        decoded: 0,
        is_words: false,
        has_one_group_sos: false,
        other_shapes: false,
        could_be_text: false,
    })
}

fn to_text(input: &str) -> Result<Translation, MorseError> {
    let mut text = String::with_capacity(input.len() / 2);
    let mut code = String::with_capacity(input.len());
    let mut unknown = Vec::new();
    let (mut decoded, mut other_groups) = (0, 0);
    let mut has_one_group_sos = false;
    for (line, line_break) in lines(input) {
        let words = words_of_groups(line);
        for (at, word) in words.iter().enumerate() {
            if at > 0 {
                text.push(' ');
                code.push_str(" / ");
            }
            code.push_str(&word.join(" "));
            for group in word {
                if let Some((letter, _)) = CODES.iter().find(|(_, code)| code == group) {
                    text.push(*letter);
                    decoded += 1;
                } else if group == ONE_GROUP_SOS {
                    text.push_str("SOS");
                    decoded += 1;
                    has_one_group_sos = true;
                } else {
                    text.push_str(UNKNOWN);
                    other_groups += usize::from(group.contains(|c| signals(c).is_none()));
                    unknown.push(group.clone());
                }
            }
        }
        text.push_str(line_break);
        code.push_str(line_break);
    }
    if code.trim().is_empty() {
        return Err(MorseError::Empty);
    }
    let is_plain = |c: char| matches!(c, '.' | '-') || signals(c).is_none();
    Ok(Translation {
        direction: Direction::ToText,
        is_sos: has_sos(&text),
        text,
        code,
        left_out: Vec::new(),
        unknown: each_once(unknown),
        decoded,
        is_words: other_groups > decoded,
        has_one_group_sos,
        other_shapes: !input.chars().all(is_plain),
        could_be_text: false,
    })
}

/// The groups of one line, word by word. A slash, a tab or at least three spaces of
/// any width stand between words. Web pages often have spaces that do not break.
fn words_of_groups(line: &str) -> Vec<Vec<String>> {
    let mut words: Vec<Vec<String>> = Vec::new();
    let mut group = String::new();
    let mut word = Vec::new();
    let mut spaces = 0;
    for c in line.chars().chain(['/']) {
        let is_gap = c == '/' || c.is_whitespace();
        if !is_gap {
            spaces = 0;
            match signals(c) {
                Some(signals) => group.push_str(signals),
                None => group.push(c),
            }
            continue;
        }
        if !group.is_empty() {
            word.push(std::mem::take(&mut group));
        }
        spaces += if matches!(c, '/' | '\t') { 3 } else { 1 };
        if spaces >= 3 && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    words
}

/// What a dot or a dash of any shape stands for.
fn signals(c: char) -> Option<&'static str> {
    match c {
        '.' | '\u{b7}' | '\u{2022}' | '\u{2024}' | '\u{2027}' | '\u{2219}' | '\u{22c5}'
        | '\u{25cf}' => Some("."),
        '\u{2026}' => Some("..."),
        '-' | '\u{2010}'..='\u{2015}' | '\u{2212}' => Some("-"),
        _ => None,
    }
}

/// Characters without a shape of their own, which often come along with a copied
/// text: soft hyphens, joiners, marks for the direction and variation selectors.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fe00}'..='\u{fe0f}')
}

fn code_of(cluster: &str) -> Option<&'static str> {
    // An accent may be a character of its own.
    let mut characters = cluster.nfc().filter(|c| !is_invisible(*c));
    let c = characters.next().filter(|_| characters.next().is_none())?;
    let c = match c {
        '\u{2018}' | '\u{2019}' | '\u{2032}' => '\'',
        '\u{201c}'..='\u{201e}' => '"',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '\u{d7}' => 'X',
        '\u{f7}' => '/',
        '\u{e9}' => '\u{c9}',
        _ => c.to_ascii_uppercase(),
    };
    let found = CODES.iter().find(|(letter, _)| *letter == c);
    found.map(|(_, code)| *code)
}

fn has_sos(text: &str) -> bool {
    let is_sos = |text: &str| {
        let letters = text.chars().filter(|c| c.is_alphanumeric());
        letters.map(|c| c.to_ascii_uppercase()).eq("SOS".chars())
    };
    is_sos(text) || text.split_whitespace().any(is_sos)
}

impl Translation {
    pub fn remarks(&self, shown: &mut Shown, chance: &mut Chance<'_>) -> Remarks {
        let left_out = |c| self.left_out.iter().any(|known| known == c);
        let notices = [
            self.could_be_text.then(|| COULD_BE_TEXT.to_owned()),
            (self.other_shapes && !self.is_words)
                .then(|| READ_AS.replace("{code}", &self.beginning())),
            about(&self.left_out, ONE_LEFT_OUT, LEFT_OUT),
            left_out("!").then(|| EXCLAMATION.to_owned()),
            (left_out("&") || left_out("$") || left_out("%")).then(|| AS_A_WORD.to_owned()),
            (self.has_one_group_sos && !self.is_words).then(|| SOS_AS_ONE_GROUP.to_owned()),
            if self.is_words {
                Some(WORDS_NOT_CODE.to_owned())
            } else {
                about(&self.unknown, ONE_UNKNOWN, SEVERAL_UNKNOWN)
            },
        ];
        let nothing_read = self.direction == Direction::ToText && self.decoded == 0;
        let line = if self.is_words || nothing_read {
            None
        } else if self.is_sos {
            Some(SOS)
        } else {
            self.joke(shown, chance)
        };
        let (dots, dashes) = self.count();
        Remarks {
            notices: notices.into_iter().flatten().collect(),
            line: line.map(|line| {
                line.replace("{d}", &with_commas(dots))
                    .replace("{m}", &with_commas(dashes))
            }),
        }
    }

    fn joke(&self, shown: &mut Shown, chance: &mut Chance<'_>) -> Option<&'static str> {
        let (dots, dashes) = self.count();
        let several_groups = {
            let groups = self.code.split_whitespace().filter(|group| *group != "/");
            groups.count() > 1
        };
        let mut rare = RARE.to_vec();
        rare.extend(that_fit(&[(dashes > 0, DASHES_ASKED)]));
        if self.direction == Direction::ToMorse {
            let has = |sign: &str| self.code.split_whitespace().any(|group| group == sign);
            let fitting = that_fit(&[
                (dots == 0 || dashes == 0, ONE_SIGNAL),
                (has("..--.."), QUESTION_MARK),
                (has("--..--"), COMMA),
            ]);
            let mut lines = TO_MORSE.to_vec();
            lines.extend(that_fit(&[
                (several_groups, GAPS),
                (dots > 0 && dashes > 0, TWO_SIGNALS),
                (dashes > 0, STAPLER),
                (dashes > 0, HYPHEN),
                (self.left_out.is_empty(), NOTHING_LOST),
                (dots > 1 && dashes > 1, COUNT),
            ]));
            return shown.next(&fitting, &rare, &lines, chance);
        }
        let known = self.text.replace(UNKNOWN, " ");
        let mut words = known.split(|c: char| !c.is_alphabetic());
        let mut lines = that_fit(&[
            (true, IN_THERE),
            (known.contains(char::is_alphabetic), CAPITALS),
            (words.any(|word| word.chars().nth(1).is_some()), PLAIN_WORDS),
            (dots > 0, DOTS),
        ]);
        if self.unknown.is_empty() {
            lines.extend(ALL_KNOWN);
            lines.extend(that_fit(&[(several_groups, IT_WAS_THE_GAPS)]));
        }
        shown.next(&[], &rare, &lines, chance)
    }

    /// The code on one line, cut between two letters if it is long, because it
    /// stands in a sentence. The view has all of it in `code`.
    fn beginning(&self) -> String {
        const MOST: usize = 200;
        let lines: Vec<&str> = lines(&self.code)
            .map(|(line, _)| line)
            .filter(|line| !line.is_empty())
            .take(MOST)
            .collect();
        let code = lines.join(" / ");
        let Some((end, _)) = code.char_indices().nth(MOST) else {
            return code;
        };
        let cut = &code[..end];
        let cut = cut.rfind(' ').map_or(cut, |end| &cut[..end]);
        format!("{cut} [...]")
    }

    /// How many dots and dashes the code has.
    fn count(&self) -> (usize, usize) {
        (
            self.code.matches('.').count(),
            self.code.matches('-').count(),
        )
    }

    /// The sound of the code, or nothing if it has neither a dot nor a dash. The
    /// periods and hyphens of plain words are no code.
    pub fn beeps(&self) -> Option<Beeps> {
        let beeps = Beeps::new(&self.code);
        (beeps.units > 0 && !self.is_words).then_some(beeps)
    }

    /// What to say when the beeps have ended.
    pub fn after_beeps(
        &self,
        how: Ended,
        shown: &mut Shown,
        chance: &mut Chance<'_>,
    ) -> Option<&'static str> {
        let beeps = Beeps::new(&self.code);
        match how {
            Ended::Trombone => Some(TROMBONE),
            Ended::Stopped => Some(STOPPED),
            Ended::Finished if beeps.stop_early() => Some(LIMIT_REACHED),
            Ended::Finished if self.is_sos => Some(SOS),
            Ended::Finished => {
                let mut lines = SENT.to_vec();
                let tones: usize = beeps.tones.iter().map(|(_, length)| length).sum();
                lines.extend(that_fit(&[
                    (beeps.units > 2 * tones, MOSTLY_PAUSES),
                    (self.code.trim_end().ends_with('.'), LAST_DOT),
                ]));
                shown.next_of(&lines, chance)
            }
        }
    }
}

// The beeps.

/// Every sound that Sneck makes itself has one channel and this many frames in
/// a second.
pub const FRAMES_PER_SECOND: usize = 48_000;

/// One dot at 20 words a minute, where a word is PARIS and lasts 50 dots.
const UNIT_MS: usize = 60;
const FRAMES_PER_UNIT: usize = FRAMES_PER_SECOND * UNIT_MS / 1_000;
const MAX_SECONDS: usize = 60;
const MAX_UNITS: usize = MAX_SECONDS * 1_000 / UNIT_MS;
const PITCH: f64 = 600.0;
/// Out of 1. Headphones may be on, and the tone is a plain one.
const PEAK: f64 = 0.2;
/// Each tone takes 5 ms to start and to end, so that it does not click.
const FADE: usize = FRAMES_PER_SECOND / 200;

/// Why there was no more sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Everything in [`Beeps::samples`] was played.
    Finished,
    /// The person stopped it.
    Stopped,
    /// Action 99 needed the speaker.
    Trombone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SoundError {
    #[error("Sound is off, so nothing was played. Turn it on, or read the code above.")]
    Off,
    #[error("No speakers or headphones were found. Connect some, then press Play beeps.")]
    NoOutput,
    #[error("The sound output changed, so the beeps stopped. Press Play beeps to start again.")]
    OutputChanged,
    #[error(
        "The sound output did not open, so nothing was played. Check the sound settings, then try again."
    )]
    OutputDidNotOpen,
}

/// The state of the default output, as the system tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    /// 0 to 100, or nothing if it does not say.
    pub volume: Option<u8>,
    pub muted: Option<bool>,
}

impl Output {
    pub fn is_silent(self) -> bool {
        self.muted == Some(true) || self.volume == Some(0)
    }
}

/// Whether the beeps would be heard. `None` means that there is no output.
pub fn check_output(output: Option<Output>) -> Result<(), SoundError> {
    match output {
        None => Err(SoundError::NoOutput),
        Some(output) if output.is_silent() => Err(SoundError::Off),
        Some(_) => Ok(()),
    }
}

/// A message as tones. Times are in units, the length of one dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beeps {
    /// When each tone starts and how long it lasts. Those that would end after 60
    /// seconds are left out, because half a dash would be a dot.
    tones: Vec<(usize, usize)>,
    /// The length of the whole message, with everything that is left out.
    units: usize,
}

impl Beeps {
    /// A dash lasts as long as 3 dots. The gap in a letter is 1 dot long, between
    /// letters 3 and between words 7. A new line starts a new word.
    fn new(code: &str) -> Self {
        let mut tones = Vec::new();
        let mut units = 0;
        let mut gap = 0;
        for c in code.chars() {
            let length = match c {
                '.' => 1,
                '-' => 3,
                _ if units == 0 => continue,
                ' ' => {
                    gap = gap.max(3);
                    continue;
                }
                _ if c == '/' || c.is_whitespace() => {
                    gap = 7;
                    continue;
                }
                _ => continue,
            };
            let start = units + gap;
            units = start + length;
            gap = 1;
            if units <= MAX_UNITS {
                tones.push((start, length));
            }
        }
        Self { tones, units }
    }

    /// Whether the message is longer than the limit.
    pub fn stop_early(&self) -> bool {
        self.units > MAX_UNITS
    }

    pub fn milliseconds(&self) -> usize {
        self.units * UNIT_MS
    }

    /// The length of the whole message, for the place beside the button.
    pub fn length(&self) -> String {
        let ms = self.milliseconds();
        if self.stop_early() {
            return OVER_60.replace("{s}", &with_commas(ms.div_ceil(1_000)));
        }
        let tenths = (ms + 50) / 100;
        LENGTH.replace("{s}", &format!("{}.{}", tenths / 10, tenths % 10))
    }

    /// The sound itself, from -1 to 1, up to the end of the last tone.
    pub fn samples(&self) -> Vec<f32> {
        let end = self
            .tones
            .last()
            .map_or(0, |(start, length)| start + length);
        let mut samples = vec![0.0; end * FRAMES_PER_UNIT];
        for (start, length) in &self.tones {
            let tone = &mut samples[start * FRAMES_PER_UNIT..][..length * FRAMES_PER_UNIT];
            let last = tone.len() - 1;
            for (at, sample) in tone.iter_mut().enumerate() {
                let angle = 2.0 * PI * PITCH * at as f64 / FRAMES_PER_SECOND as f64;
                *sample = (PEAK * angle.sin() * fade(at.min(last - at), FADE)) as f32;
            }
        }
        samples
    }
}

/// Rises from 0 to 1 in a soft curve, `at` steps into a fade of `length` steps.
pub(super) fn fade(at: usize, length: usize) -> f64 {
    if at >= length {
        return 1.0;
    }
    (1.0 - (PI * at as f64 / length as f64).cos()) / 2.0
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::a091_make_text_sarcastic::testing::*;
    use super::*;

    fn auto(text: &str) -> Translation {
        translate(text, None).unwrap()
    }

    fn encode(text: &str) -> String {
        translate(text, Some(Direction::ToMorse)).unwrap().text
    }

    fn decode(code: &str) -> String {
        translate(code, Some(Direction::ToText)).unwrap().text
    }

    #[test]
    fn the_example_of_the_spec() {
        let code = ".... . .-.. .-.. --- --..-- / .-- --- .-. .-.. -.. ..--..";
        let there = auto("Hello, world?");
        assert_eq!(
            (there.direction, there.text.as_str()),
            (Direction::ToMorse, code)
        );
        let back = auto(code);
        assert_eq!(
            (back.direction, back.text.as_str()),
            (Direction::ToText, "HELLO, WORLD?")
        );

        let beeps = auto("SOS").beeps().unwrap();
        assert_eq!((beeps.units, beeps.milliseconds()), (27, 1_620));
        assert_eq!(beeps.samples().len(), 77_760);
        assert_eq!(beeps.length(), "1.6 seconds at 20 words a minute");
    }

    #[test]
    fn the_table_is_that_of_the_standard() {
        // Copied from the document a second time, in its own order.
        let letters = ".- -... -.-. -.. . ..-. --. .... .. .--- -.- .-.. -- -. --- .--. --.- .-. ... - ..- ...- .-- -..- -.-- --..";
        assert_eq!(
            encode("a b c d e f g h i j k l m n o p q r s t u v w x y z").replace("/ ", ""),
            letters
        );
        assert_eq!(
            encode("1234567890"),
            ".---- ..--- ...-- ....- ..... -.... --... ---.. ----. -----"
        );
        assert_eq!(
            encode(".,:?'-/()\"=+@"),
            ".-.-.- --..-- ---... ..--.. .----. -....- -..-. -.--. -.--.- .-..-. -...- .-.-. .--.-."
        );
        let codes: HashSet<_> = CODES.iter().map(|(_, code)| code).collect();
        assert_eq!(codes.len(), CODES.len());
        for (letter, code) in CODES {
            assert_eq!(encode(&letter.to_string()), code);
            assert_eq!(decode(code), letter.to_string());
        }
    }

    #[test]
    fn other_ways_to_write_a_character() {
        for e in ["\u{e9}", "\u{c9}", "e\u{301}"] {
            assert_eq!(encode(e), "..-..");
        }
        assert_eq!(encode("3\u{d7}4"), encode("3x4"));
        assert_eq!(encode("8\u{f7}4"), encode("8/4"));
        assert_eq!(encode("\u{201c}don\u{2019}t\u{201d}"), encode("\"don't\""));
        assert_eq!(encode("1\u{2032}15\u{2033}"), encode("1'15''"));
        for dash in '\u{2010}'..='\u{2015}' {
            assert_eq!(encode(&format!("a{dash}b")), encode("a-b"));
        }
    }

    #[test]
    fn what_has_no_code_is_listed() {
        let result = auto("a & b; c_d! 100% \u{fc}\u{f1} \u{416}\u{1f600}! $5");
        assert_eq!(result.text, encode("a b cd 100 5"));
        assert_eq!(
            result.left_out,
            [
                "&",
                ";",
                "_",
                "!",
                "%",
                "\u{fc}",
                "\u{f1}",
                "\u{416}",
                "\u{1f600}",
                "$"
            ]
        );
        let one = auto("Hi!!");
        let notices = one.remarks(&mut Shown::default(), &mut seeded(1)).notices;
        assert_eq!(
            notices,
            [
                "1 character has no Morse code and was left out: !",
                EXCLAMATION
            ]
        );
        for text in ["!", "\u{65e5}\u{672c}", "\u{1f600} & \u{200b}"] {
            let error = translate(text, None).unwrap_err();
            assert_eq!(error.title(), Some("Nothing to send"));
        }
        assert_eq!(translate(" \n", None), Err(MorseError::Empty));
    }

    #[test]
    fn too_much_text_is_refused() {
        let text = "a".repeat(MAX_BYTES);
        assert!(translate(&text, None).is_ok());
        assert_eq!(translate(&(text + "a"), None), Err(MorseError::TooLong));
    }

    #[test]
    fn lines_and_words_stay_apart() {
        assert_eq!(decode("...\n---"), "S\nO");
        assert_eq!(encode("s\no"), "...\n---");
        assert_eq!(encode("  s   o  \r\n\r\ne\n"), "... / ---\r\n\r\n.\n");
        for code in [
            "... / ---",
            ".../---",
            "...   ---",
            "...       ---",
            "...\t---",
            " / ... // --- / ",
        ] {
            assert_eq!(decode(code), "S O", "{code}");
        }
        for code in ["... ---", "...  ---", " ... --- "] {
            assert_eq!(decode(code), "SO", "{code}");
        }
    }

    #[test]
    fn the_direction() {
        for code in ["-", "...", "\u{2026}", ". /", "\u{b7}\u{2013}", "-\t.\n"] {
            assert_eq!(auto(code).direction, Direction::ToText, "{code}");
        }
        for text in ["/", "// /", "a", "... a", "!."] {
            assert_eq!(auto(text).direction, Direction::ToMorse, "{text}");
        }
        assert_eq!(encode("..."), ".-.-.- .-.-.- .-.-.-");
        assert_eq!(decode("... hi"), "S[unknown]");
        assert_eq!(
            translate("//", Some(Direction::ToText)),
            Err(MorseError::Empty)
        );
        assert_eq!(Direction::ToText.swapped(), Direction::ToMorse);
        let warns = |result: Translation| {
            result
                .remarks(&mut Shown::default(), &mut seeded(1))
                .notices
                .contains(&COULD_BE_TEXT.to_owned())
        };
        assert!(warns(auto("...")) && warns(auto(" -\n")));
        assert!(!warns(auto(".. .")));
        assert!(!warns(translate("...", Some(Direction::ToText)).unwrap()));
    }

    #[test]
    fn dots_and_dashes_of_other_shapes() {
        for code in [
            // em-dash-ok, people type it as a dash
            "\u{b7}\u{b7}\u{b7} \u{2014} \u{b7}",
            "\u{2026} \u{2013} \u{2022}",
            "\u{2219}\u{22c5}\u{2024} \u{2212} \u{2027}",
        ] {
            let result = auto(code);
            assert_eq!(result.text, "STE");
            let notices = result
                .remarks(&mut Shown::default(), &mut seeded(1))
                .notices;
            assert_eq!(notices, ["Read as: ... - ."]);
        }
        let read_as = |code: &str| {
            let result = auto(code);
            let remarks = result.remarks(&mut Shown::default(), &mut no_chance);
            remarks.notices[0].clone()
        };
        assert_eq!(
            read_as("\u{b7}\n\n-\r\n\u{b7} \u{b7}"),
            "Read as: . / - / . ."
        );
        // A long message is cut between two letters.
        assert_eq!(
            read_as(&"\u{2026} ".repeat(50)),
            format!("Read as: {}", vec!["..."; 50].join(" "))
        );
        assert_eq!(
            read_as(&"\u{2026} ".repeat(51)),
            format!("Read as: {} [...]", vec!["..."; 50].join(" "))
        );
    }

    #[test]
    fn nothing_to_play() {
        let result = translate("hi there", Some(Direction::ToText)).unwrap();
        assert_eq!(result.unknown, ["hi", "there"]);
        assert_eq!(result.beeps(), None);
    }

    #[test]
    fn unknown_groups_are_shown() {
        // Wait and Error are signals of the standard, but they stand for no letter.
        let result = auto("... ........ / .-... ---");
        assert_eq!(result.text, "S[unknown] [unknown]O");
        assert_eq!(result.unknown, ["........", ".-..."]);
        let notices = result
            .remarks(&mut Shown::default(), &mut seeded(1))
            .notices;
        assert_eq!(
            notices,
            ["Check for missing spaces. These 2 groups match no letter: ........, .-..."]
        );
        let remarks = auto("........").remarks(&mut Shown::default(), &mut seeded(1));
        let notice = "Check for a missing space. This group matches no letter: ........";
        assert!(remarks.notices.contains(&notice.to_owned()));
        // Nothing was read, so there is nothing to joke about.
        assert_eq!(remarks.line, None);
    }

    #[test]
    fn words_are_not_called_groups_of_signals() {
        let remarks = |text| {
            let result = translate(text, Some(Direction::ToText)).unwrap();
            result.remarks(&mut Shown::default(), &mut seeded(1))
        };
        for text in [
            "hi there",
            "I am - fine",
            "I \u{2013} am fine",
            "A \u{b7} b c\u{2026}",
            "Hi.",
            "well-known",
            "2024-12-25",
            "\u{65e5}\u{672c}",
            "please help me now / ... --- ... / thanks",
            "I am here ...---... thanks",
        ] {
            assert_eq!(remarks(text).notices, [WORDS_NOT_CODE], "{text}");
            assert_eq!(remarks(text).line, None);
            let result = translate(text, Some(Direction::ToText)).unwrap();
            assert_eq!(result.beeps(), None, "{text}");
        }
        // Mostly Morse code, with a typing mistake in it.
        assert_eq!(
            remarks("... --- x-").notices,
            ["Check for a missing space. This group matches no letter: x-"]
        );
        assert!(remarks("... --- x-").line.is_some());
        let result = translate("... --- x\u{2013}", Some(Direction::ToText)).unwrap();
        assert!(result.beeps().is_some());
        assert_eq!(
            remarks("... --- x\u{2013}").notices[0],
            "Read as: ... --- x-"
        );
    }

    #[test]
    fn sos_as_one_group() {
        let result = auto("- ...---...");
        assert_eq!(result.text, "TSOS");
        assert_eq!(
            (result.code.as_str(), result.unknown.len()),
            ("- ...---...", 0)
        );
        let result = auto("...---...");
        assert_eq!(result.text, "SOS");
        let notices = result
            .remarks(&mut Shown::default(), &mut seeded(1))
            .notices;
        assert_eq!(notices, [COULD_BE_TEXT, SOS_AS_ONE_GROUP]);
        // Played without the gaps between letters.
        assert_eq!(result.beeps().unwrap().units, 23);
    }

    #[test]
    fn what_nobody_can_see_does_not_matter() {
        // The space that does not break, and one of another width.
        assert_eq!(auto("...\u{a0}---").text, "SO");
        assert_eq!(auto(".... .\u{2003}.-..").text, "HEL");
        assert_eq!(auto(".\u{a0}\u{a0} .").text, "E E");
        for code in [
            "\u{feff}... ---",
            "...\u{200b} ---",
            "\u{202a}...\u{202c} -\u{2060}--",
            ".\u{fe0f}.. ---\u{200e}",
            "...\u{ad} ---",
        ] {
            let result = auto(code);
            assert_eq!(
                (result.text.as_str(), result.code.as_str()),
                ("SO", "... ---")
            );
            assert_eq!(
                result
                    .remarks(&mut Shown::default(), &mut no_chance)
                    .notices,
                [""; 0]
            );
        }
        for text in ["a\u{200d}b", "a\u{200c}b\u{fe0f}", "a\u{fe0e}\u{200d}b"] {
            let result = auto(text);
            assert_eq!(
                (result.text.as_str(), result.left_out.len()),
                (".- -...", 0)
            );
        }
        // A key and a heart are more than a digit and a sign.
        assert_eq!(auto("a1\u{fe0f}\u{20e3}\u{2764}\u{fe0f}").left_out.len(), 2);
    }

    #[test]
    fn there_and_back() {
        let mut chance = seeded(94);
        let own: Vec<String> = CODES
            .iter()
            .map(|(c, _)| c.to_string())
            .chain([" ".to_owned()])
            .collect();
        let own: Vec<&str> = own.iter().map(String::as_str).collect();
        for _ in 0..20_000 {
            let text = odd_text(&own, &mut chance);
            for direction in [None, Some(Direction::ToMorse), Some(Direction::ToText)] {
                let Ok(result) = translate(&text, direction) else {
                    continue;
                };
                let _ = result.remarks(&mut Shown::default(), &mut chance);
                let has_signals = result.code.contains(['.', '-']);
                let can_play = has_signals && !result.is_words;
                assert_eq!(result.beeps().is_some(), can_play, "{text:?}");
                if result.direction == Direction::ToMorse {
                    // The text without what was left out, in one size and with single spaces.
                    let expected: Vec<String> = lines(&text)
                        .map(|(line, line_break)| {
                            let words: Vec<String> = line
                                .split_whitespace()
                                .map(|word| {
                                    word.graphemes(true)
                                        .filter_map(|c| {
                                            let code = code_of(c)?;
                                            CODES
                                                .iter()
                                                .find(|(_, known)| *known == code)
                                                .map(|(c, _)| *c)
                                        })
                                        .collect()
                                })
                                .filter(|word: &String| !word.is_empty())
                                .collect();
                            words.join(" ") + line_break
                        })
                        .collect();
                    assert_eq!(decode(&result.text), expected.concat(), "{text:?}");
                } else if result.unknown.is_empty() {
                    assert_eq!(decode(&result.code), result.text, "{text:?}");
                }
            }
        }
    }

    #[test]
    fn the_lengths_of_tones_and_gaps() {
        let tones = |code| Beeps::new(code).tones;
        assert_eq!(tones(".-"), [(0, 1), (2, 3)]);
        assert_eq!(tones(". ."), [(0, 1), (4, 1)]);
        assert_eq!(tones(". / ."), [(0, 1), (8, 1)]);
        assert_eq!(tones(".\r\n\n."), [(0, 1), (8, 1)]);
        assert_eq!(tones("\n / . / "), [(0, 1)]);
        assert_eq!(Beeps::new(". / \n").units, 1);
        // One standard word and the gap after it last 50 units.
        assert_eq!(Beeps::new(&encode("paris")).units + 7, 50);
        assert_eq!(Beeps::new("").samples(), [0.0; 0]);
    }

    #[test]
    fn beeps_stop_after_60_seconds() {
        // One e and the gap after it last 4 units, so 250 of them end at 997.
        let beeps = Beeps::new(&encode(&"e".repeat(250)));
        assert!(!beeps.stop_early());
        assert_eq!(beeps.length(), "59.8 seconds at 20 words a minute");
        let exact = Beeps::new(&encode(&("e".repeat(250) + "e")));
        assert!(exact.stop_early());
        // The last one would end at 1001, so it is left out as a whole.
        assert_eq!(exact.tones.last(), Some(&(996, 1)));

        let beeps = Beeps::new(&encode(&"t".repeat(1_000)));
        assert!(beeps.stop_early());
        assert_eq!(beeps.length(), "360 seconds in full. Beeps stop after 60.");
        let samples = beeps.samples();
        assert!(samples.len() <= 60 * FRAMES_PER_SECOND);
        assert!(samples.len() > 59 * FRAMES_PER_SECOND);
        // The last tone is a whole dash, also when the next one starts in time but
        // would end too late.
        assert_eq!(beeps.tones.last(), Some(&(996, 3)));
        let later = Beeps::new(&encode(&format!("e{}", "t".repeat(1_000))));
        assert_eq!(later.tones.last(), Some(&(994, 3)));
        assert!(Beeps::new(&"- ".repeat(500_000)).samples().len() <= 60 * FRAMES_PER_SECOND);
        for units in [1_000, 1_001] {
            let beeps = Beeps {
                tones: Vec::new(),
                units,
            };
            assert_eq!(beeps.stop_early(), units == 1_001);
        }
        assert_eq!(
            Beeps {
                tones: Vec::new(),
                units: 1_001
            }
            .length(),
            "61 seconds in full. Beeps stop after 60."
        );
    }

    #[test]
    fn the_sound_is_clean() {
        let samples = auto("SOS").beeps().unwrap().samples();
        assert_eq!((samples[0], samples[samples.len() - 1]), (0.0, 0.0));
        let peak = samples
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!((0.19..=0.2).contains(&peak), "{peak}");
        // The steepest step of a pure tone at full level. A click would be steeper.
        let steepest = 0.2 * (2.0 * PI * PITCH / FRAMES_PER_SECOND as f64) as f32;
        assert!(
            samples
                .windows(2)
                .all(|two| (two[1] - two[0]).abs() <= steepest * 1.05)
        );
        // Silence in the gaps and sound in the tones.
        let unit = |at: usize| &samples[at * FRAMES_PER_UNIT..(at + 1) * FRAMES_PER_UNIT];
        for at in 0..27 {
            let sounds = matches!(at, 0 | 2 | 4 | 8..=10 | 12..=14 | 16..=18 | 22 | 24 | 26);
            assert_eq!(unit(at).iter().any(|sample| *sample != 0.0), sounds, "{at}");
        }
    }

    #[test]
    fn a_silent_output_is_an_error() {
        let output = |volume, muted| check_output(Some(Output { volume, muted }));
        assert_eq!(check_output(None), Err(SoundError::NoOutput));
        assert_eq!(output(Some(30), Some(true)), Err(SoundError::Off));
        assert_eq!(output(Some(0), Some(false)), Err(SoundError::Off));
        assert_eq!(output(Some(1), None), Ok(()));
        assert_eq!(output(None, None), Ok(()));
    }

    fn all_lines(text: &str) -> HashSet<String> {
        let result = auto(text);
        let one = |seed| {
            result
                .remarks(&mut Shown::default(), &mut seeded(seed))
                .line
        };
        (0..400).filter_map(one).collect()
    }

    #[test]
    fn sos_is_always_plain() {
        for text in [
            "SOS",
            " s.o.s. ",
            "S O S",
            "Send SOS now",
            "... --- ...",
            "...---...",
            "s\no\ns",
            "SOS!",
        ] {
            assert_eq!(all_lines(text), HashSet::from([SOS.to_owned()]), "{text}");
            let after =
                auto(text).after_beeps(Ended::Finished, &mut Shown::default(), &mut seeded(1));
            assert_eq!(after, Some(SOS));
        }
        for text in ["sosa", "so", ".. .--- ..."] {
            assert!(!all_lines(text).contains(SOS), "{text}");
        }
    }

    #[test]
    fn the_lines_fit_the_result() {
        let only = |line: &str| HashSet::from([line.to_owned()]);
        assert_eq!(all_lines("he"), only(ONE_SIGNAL));
        assert_eq!(all_lines("a?"), only(QUESTION_MARK));
        assert_eq!(all_lines("a,"), only(COMMA));
        assert!(all_lines("an").contains("2 dots and 2 dashes. No spares were used."));
        assert!(!all_lines("a").iter().any(|line| line.contains("spares")));
        let known = all_lines(".- .");
        assert_eq!(known.len(), 4 + ALL_KNOWN.len() + 1 + RARE.len() + 1);
        assert!(known.contains(PLAIN_WORDS) && known.contains(IT_WAS_THE_GAPS));
        for text in [".-", ".- / .", ".- ........ .", "..--- ..---"] {
            assert!(!all_lines(text).contains(PLAIN_WORDS), "{text}");
        }
        assert!(!all_lines("-.").contains(IT_WAS_THE_GAPS));
        // The line depends on what is in the code.
        let to_morse = all_lines("an");
        for (without, lines) in [
            ("a", &[GAPS][..]),
            ("i", &[TWO_SIGNALS, STAPLER, HYPHEN, DASHES_ASKED]),
            ("m", &[TWO_SIGNALS]),
            ("an!", &[NOTHING_LOST]),
        ] {
            let result = auto(without);
            let mut chance = seeded(94);
            let mut shown = Shown::default();
            let seen: HashSet<_> = (0..400)
                .filter_map(|_| result.remarks(&mut shown, &mut chance).line)
                .collect();
            for line in lines {
                assert!(to_morse.contains(*line), "{line}");
                assert!(!seen.contains(*line), "{without}: {line}");
            }
        }
        let unknown = all_lines(".- ........");
        assert!(ALL_KNOWN.iter().all(|line| !unknown.contains(*line)));
        assert!(!all_lines(".---- .----").contains(CAPITALS));
        assert!(!all_lines("........").contains(CAPITALS));

        let after = |text: &str| -> HashSet<_> {
            (0..99)
                .filter_map(|seed| {
                    auto(text).after_beeps(
                        Ended::Finished,
                        &mut Shown::default(),
                        &mut seeded(seed),
                    )
                })
                .collect()
        };
        assert!(after("an").contains(LAST_DOT) && !after("na").contains(LAST_DOT));
        assert!(after("a nee").contains(MOSTLY_PAUSES) && !after("0").contains(MOSTLY_PAUSES));
        assert_eq!(after(&"t".repeat(1_000)), HashSet::from([LIMIT_REACHED]));
        let mut shown = Shown::default();
        assert_eq!(
            auto("a").after_beeps(Ended::Stopped, &mut shown, &mut no_chance),
            Some(STOPPED)
        );
        assert_eq!(
            auto("a").after_beeps(Ended::Trombone, &mut shown, &mut no_chance),
            Some(TROMBONE)
        );
    }

    #[test]
    fn long_and_hostile_text_is_fast() {
        for piece in [
            "a",
            "!",
            " ",
            ".",
            ". ",
            "/",
            "\n",
            "\u{2026}",
            "a\u{301}",
            "\u{200d}",
            "a\u{200d}",
        ] {
            for direction in [Direction::ToMorse, Direction::ToText] {
                if let Ok(result) = translate(&piece.repeat(200_000), Some(direction)) {
                    let _ = result.remarks(&mut Shown::default(), &mut no_chance);
                    let _ = result.beeps().map(|beeps| beeps.samples());
                }
            }
        }
        let every: String = ('\u{4e00}'..='\u{9fff}').chain(['a']).collect();
        assert_eq!(auto(&every).left_out.len(), 0x5200);
    }

    #[test]
    fn everything_is_well_written() {
        for list in [&TO_MORSE[..], &ALL_KNOWN, &RARE, &SENT] {
            assert_well_written(list);
        }
        assert_well_written(&[
            HINT,
            COPIED,
            SWAP_DIRECTION,
            PLAY,
            STOP,
            PLAYING,
            SLASH_HINT,
            UNKNOWN,
            COUNT,
            GAPS,
            TWO_SIGNALS,
            STAPLER,
            HYPHEN,
            NOTHING_LOST,
            IT_WAS_THE_GAPS,
            IN_THERE,
            PLAIN_WORDS,
            DASHES_ASKED,
            WORDS_NOT_CODE,
            SOS_AS_ONE_GROUP,
            MOSTLY_PAUSES,
            ONE_SIGNAL,
            QUESTION_MARK,
            COMMA,
            SOS,
            CAPITALS,
            DOTS,
            COULD_BE_TEXT,
            READ_AS,
            ONE_LEFT_OUT,
            LEFT_OUT,
            EXCLAMATION,
            AS_A_WORD,
            ONE_UNKNOWN,
            SEVERAL_UNKNOWN,
            LENGTH,
            OVER_60,
            LAST_DOT,
            LIMIT_REACHED,
            STOPPED,
            TROMBONE,
        ]);
        for direction in [Direction::ToMorse, Direction::ToText] {
            assert_well_written(&[direction.label()]);
        }
        for error in [
            MorseError::Empty,
            MorseError::TooLong,
            MorseError::NothingToSend,
        ] {
            assert_well_written(&[&error.to_string()]);
            assert_well_written(error.title().as_slice());
        }
        for error in [
            SoundError::Off,
            SoundError::NoOutput,
            SoundError::OutputChanged,
            SoundError::OutputDidNotOpen,
        ] {
            assert_well_written(&[&error.to_string()]);
        }
    }
}
