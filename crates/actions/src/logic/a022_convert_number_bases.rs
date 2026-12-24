//! Action 22: Convert number bases.

use std::fmt;

use num_bigint::{BigInt, Sign};
use unicode_segmentation::UnicodeSegmentation;

/// The longest number, counted in decimal digits.
const LONGEST: usize = 10_000;

/// Spaces that people and programs put between groups of digits: the plain one
/// and the no-break, thin and narrow no-break ones.
const SPACES: [char; 4] = [' ', '\u{a0}', '\u{2009}', '\u{202f}'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Binary,
    Octal,
    Decimal,
    Hexadecimal,
}

/// A whole number in every base. Only decimal has no prefix, and a minus sign
/// comes before the prefix, so each text can be converted back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    pub value: BigInt,
    pub read_as: Base,
    pub binary: BinaryText,
    pub octal: String,
    pub decimal: String,
    pub hexadecimal: String,
    pub notes: Vec<NumberNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryText {
    pub copy: String,
    /// The same with a space between groups of four digits, if it is long.
    pub shown: String,
}

/// Something to know about a result. Its text is for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberNote {
    LeadingZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Bits8,
    Bits16,
    Bits32,
    Bits64,
}

/// Every bit of a fixed width, without prefixes, because these digits stand for
/// a negative number only within that width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwosComplement {
    pub binary: BinaryText,
    pub hexadecimal: String,
}

/// Why a text is not a whole number. Positions count visible characters from 1.
/// `try_base` is a base that can read the same text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NumberError {
    #[error("Type a whole number, such as 255, 0xff or 0b1010")]
    Empty,
    #[error("Add at least one digit")]
    NoDigits,
    #[error("Put the sign before {prefix}, as in -{prefix}1", prefix = .0.prefix())]
    SignAfterPrefix(Base),
    #[error("{} at character {position} does not fit in {base}{}", quoted(.digit), switch(*.try_base))]
    WrongDigit {
        digit: String,
        base: Base,
        position: usize,
        try_base: Option<Base>,
    },
    #[error(
        "Only whole numbers can be converted. This one has a decimal point at character {position}"
    )]
    Fraction { position: usize },
    #[error(
        "This is scientific notation. Write out every digit, so 1e3 becomes 1000{}",
        switch(*.try_base)
    )]
    Scientific { try_base: Option<Base> },
    #[error("Remove the comma at character {position}. Only decimal numbers can have commas")]
    CommaOutsideDecimal { position: usize },
    #[error("Commas can only separate groups of digits, as in 1,000,000")]
    CommaGroups,
    #[error("This number is too long. The limit is 10,000 decimal digits")]
    TooLong,
    #[error("{}", does_not_fit(*.width))]
    DoesNotFit { width: Width },
}

impl Base {
    pub fn radix(self) -> u32 {
        match self {
            Self::Binary => 2,
            Self::Octal => 8,
            Self::Decimal => 10,
            Self::Hexadecimal => 16,
        }
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Self::Binary => "0b",
            Self::Octal => "0o",
            Self::Decimal => "",
            Self::Hexadecimal => "0x",
        }
    }

    /// How many digits the largest number of 10,000 decimal digits has.
    fn longest(self) -> usize {
        match self {
            Self::Binary => 33_220,
            Self::Octal => 11_074,
            Self::Decimal => LONGEST,
            Self::Hexadecimal => 8_305,
        }
    }
}

impl fmt::Display for Base {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Binary => "binary",
            Self::Octal => "octal",
            Self::Decimal => "decimal",
            Self::Hexadecimal => "hexadecimal",
        })
    }
}

impl fmt::Display for NumberNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::LeadingZero => {
                "Some programming languages read a number that starts with 0 as octal"
            }
        })
    }
}

impl Conversion {
    /// Such as `Read as decimal`.
    pub fn read_as_text(&self) -> String {
        format!("Read as {}", self.read_as)
    }
}

impl Width {
    pub fn bits(self) -> u32 {
        match self {
            Self::Bits8 => 8,
            Self::Bits16 => 16,
            Self::Bits32 => 32,
            Self::Bits64 => 64,
        }
    }

    fn limits(self) -> (i64, i64) {
        let spare = 64 - self.bits();
        (i64::MIN >> spare, i64::MAX >> spare)
    }
}

fn switch(try_base: Option<Base>) -> String {
    try_base.map_or_else(String::new, |base| format!(". Switch to {base} to read it"))
}

fn quoted(digit: &str) -> String {
    format!("\"{}\"", with_codes(digit))
}

/// Writes characters that cannot be seen by their code, such as `<U+200B>`, so a
/// message can show them. Spaces stay.
pub(super) fn with_codes(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        if character != ' ' && is_hidden(character) {
            shown.push_str(&format!("<U+{:04X}>", u32::from(character)));
        } else {
            shown.push(character);
        }
    }
    shown
}

/// Whether nothing is drawn for a character: white space, controls, and what
/// Unicode calls `Default_Ignorable_Code_Point`. Some of those change the
/// direction of the text after them.
pub(super) fn is_hidden(character: char) -> bool {
    character.is_whitespace()
        || character.is_control()
        || matches!(
            character,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{3164}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fff8}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

fn does_not_fit(width: Width) -> String {
    let (lowest, highest) = width.limits();
    let advice = if width == Width::Bits64 {
        ""
    } else {
        ". Choose more bits"
    };
    let bits = width.bits();
    format!("Only {lowest} to {highest} fit in the {bits}-bit view{advice}")
}

/// Reads a whole number and writes it in every base. Without `base`, a prefix
/// decides, and a number without one is decimal. Hidden characters around it are
/// ignored.
pub fn convert_number(text: &str, base: Option<Base>) -> Result<Conversion, NumberError> {
    let text = text.trim_end_matches(is_hidden);
    let trimmed = text.trim_start_matches(is_hidden);
    if trimmed.is_empty() {
        return Err(NumberError::Empty);
    }
    let (sign, unsigned) = match trimmed.strip_prefix(['-', '+']) {
        Some(rest) if trimmed.starts_with('-') => (Sign::Minus, rest),
        Some(rest) => (Sign::Plus, rest),
        None => (Sign::Plus, trimmed),
    };
    let unsigned = unsigned.trim_start_matches(SPACES);
    // With hexadecimal chosen, 0b1 is three digits and no prefix.
    let prefixed = [Base::Binary, Base::Octal, Base::Hexadecimal]
        .into_iter()
        .filter(|found| base.is_none_or(|chosen| chosen == *found))
        .find_map(|found| {
            let start = unsigned.get(..2)?;
            let digits = unsigned.get(2..)?;
            start
                .eq_ignore_ascii_case(found.prefix())
                .then_some((found, digits))
        });
    let read_as = base
        .or(prefixed.map(|(found, _)| found))
        .unwrap_or(Base::Decimal);
    let body = prefixed.map_or(unsigned, |(_, digits)| digits);
    if prefixed.is_some() && body.trim_start_matches(SPACES).starts_with(['-', '+']) {
        return Err(NumberError::SignAfterPrefix(read_as));
    }

    let assumed = base.is_none() && prefixed.is_none();
    let before = &text[..text.len() - body.len()];
    let digits = read_digits(body, before.graphemes(true).count(), read_as, assumed)?;

    let value =
        BigInt::from_radix_be(sign, &digits, read_as.radix()).ok_or(NumberError::NoDigits)?;
    let decimal = value.to_str_radix(10);
    if decimal.trim_start_matches('-').len() > LONGEST {
        return Err(NumberError::TooLong);
    }
    let mut notes = Vec::new();
    if assumed && body.starts_with('0') && digits.iter().all(|digit| *digit < 8) && digits.len() > 1
    {
        notes.push(NumberNote::LeadingZero);
    }
    let written = |base| written(&value, base);
    Ok(Conversion {
        read_as,
        binary: binary_text(written(Base::Binary)),
        octal: written(Base::Octal),
        decimal,
        hexadecimal: written(Base::Hexadecimal),
        notes,
        value,
    })
}

/// Shows all bits of a number as a computer stores it in a signed integer.
pub fn twos_complement(value: &BigInt, width: Width) -> Result<TwosComplement, NumberError> {
    let (lowest, highest) = width.limits();
    let value = i64::try_from(value)
        .ok()
        .filter(|value| (lowest..=highest).contains(value))
        .ok_or(NumberError::DoesNotFit { width })?;
    let bits = value.cast_unsigned() & (u64::MAX >> (64 - width.bits()));
    let digits = width.bits() as usize;
    Ok(TwosComplement {
        binary: binary_text(format!("{bits:0digits$b}")),
        hexadecimal: format!("{bits:0width$x}", width = digits / 4),
    })
}

/// The value of each digit, without zeros at the start. It stops as soon as the
/// number is too long, however long the text is.
fn read_digits(
    body: &str,
    before: usize,
    base: Base,
    assumed: bool,
) -> Result<Vec<u8>, NumberError> {
    let mut digits = Vec::new();
    let mut any = false;
    let mut commas = false;
    // Digits since the last comma or the start.
    let mut group = 0_usize;
    for (index, cluster) in body.graphemes(true).enumerate() {
        let position = before + index + 1;
        let mut characters = cluster.chars();
        let single = characters.next().filter(|_| characters.next().is_none());
        match single {
            Some('_') => continue,
            Some(space) if SPACES.contains(&space) => continue,
            Some(',') if base != Base::Decimal => {
                return Err(NumberError::CommaOutsideDecimal { position });
            }
            Some(',') => {
                // Groups of thousands have three digits. In India, those in the
                // middle have two.
                let fits = if commas { 2..=3 } else { 1..=3 };
                if !fits.contains(&group) {
                    return Err(NumberError::CommaGroups);
                }
                commas = true;
                group = 0;
                continue;
            }
            _ => {}
        }
        let value = single
            .and_then(|digit| digit.to_digit(base.radix()))
            .and_then(|digit| u8::try_from(digit).ok());
        let Some(value) = value else {
            let try_base = (assumed && is_hexadecimal(body)).then_some(Base::Hexadecimal);
            return Err(if base == Base::Decimal && is_scientific(body) {
                NumberError::Scientific { try_base }
            } else if single == Some('.') {
                NumberError::Fraction { position }
            } else {
                NumberError::WrongDigit {
                    // A cluster can hold any number of accents.
                    digit: cluster.chars().take(8).collect(),
                    base,
                    position,
                    try_base,
                }
            });
        };
        any = true;
        group += 1;
        if value > 0 || !digits.is_empty() {
            digits.push(value);
        }
        if digits.len() > base.longest() {
            return Err(NumberError::TooLong);
        }
    }
    if !any {
        return Err(NumberError::NoDigits);
    }
    if commas && group != 3 {
        return Err(NumberError::CommaGroups);
    }
    Ok(digits)
}

fn is_hexadecimal(body: &str) -> bool {
    body.chars()
        .all(|digit| digit.is_ascii_hexdigit() || digit == '_' || SPACES.contains(&digit))
}

/// Digits that may have a point, then `e`, a sign if there is one, and digits.
fn is_scientific(body: &str) -> bool {
    let Some((number, exponent)) = body.split_once(['e', 'E']) else {
        return false;
    };
    let exponent = exponent.strip_prefix(['-', '+']).unwrap_or(exponent);
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits(&number.replacen('.', "", 1)) && digits(exponent)
}

/// Lower case digits after the prefix, with a minus sign before it.
fn written(value: &BigInt, base: Base) -> String {
    let digits = value.magnitude().to_str_radix(base.radix());
    let sign = if value.sign() == Sign::Minus { "-" } else { "" };
    format!("{sign}{}{digits}", base.prefix())
}

fn binary_text(copy: String) -> BinaryText {
    let start = copy.find('b').map_or(0, |prefix| prefix + 1);
    let (prefix, digits) = copy.split_at(start);
    if digits.len() <= 8 {
        return BinaryText {
            shown: copy.clone(),
            copy,
        };
    }
    let mut shown = prefix.to_owned();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(4) {
            shown.push(' ');
        }
        shown.push(digit);
    }
    BinaryText { copy, shown }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::Base::{Binary, Decimal, Hexadecimal, Octal};
    use super::*;

    fn read(text: &str) -> Conversion {
        convert_number(text, None).unwrap_or_else(|error| panic!("{text}: {error}"))
    }

    fn error(text: &str) -> NumberError {
        convert_number(text, None).unwrap_err()
    }

    fn decimal(text: &str) -> String {
        read(text).decimal
    }

    #[test]
    fn the_example_in_the_spec() {
        let large = read("18446744073709551616");
        assert_eq!(large.read_as_text(), "Read as decimal");
        assert_eq!(large.hexadecimal, "0x10000000000000000");
        assert_eq!(large.octal, "0o2000000000000000000000");
        assert_eq!(large.binary.copy, format!("0b1{}", "0".repeat(64)));
        for text in [
            &large.hexadecimal,
            &large.octal,
            &large.binary.copy,
            &large.binary.shown,
            &large.decimal,
        ] {
            assert_eq!(decimal(text), "18446744073709551616", "{text}");
        }

        assert_eq!(decimal("-0xff"), "-255");
        assert_eq!(error("0x-ff"), NumberError::SignAfterPrefix(Hexadecimal));
        assert_eq!(
            error("0x-ff").to_string(),
            "Put the sign before 0x, as in -0x1"
        );
        let minus_one = twos_complement(&read("-1").value, Width::Bits8).unwrap();
        assert_eq!(minus_one.binary.copy, "11111111");
        assert_eq!(minus_one.binary.shown, "11111111");
    }

    #[test]
    fn a_prefix_sets_the_base() {
        for (text, base, value) in [
            ("0b1010", Binary, "10"),
            ("0B1010", Binary, "10"),
            ("0o17", Octal, "15"),
            ("0XfF", Hexadecimal, "255"),
            ("10", Decimal, "10"),
            ("+0x10", Hexadecimal, "16"),
            ("  - 0x10\n", Hexadecimal, "-16"),
        ] {
            assert_eq!(read(text).read_as, base, "{text}");
            assert_eq!(decimal(text), value, "{text}");
        }
    }

    #[test]
    fn a_chosen_base_wins_over_a_prefix() {
        let chosen = |text, base| convert_number(text, Some(base)).map(|read| read.decimal);
        assert_eq!(chosen("0b1", Hexadecimal), Ok("177".to_owned()));
        assert_eq!(chosen("0xb1", Hexadecimal), Ok("177".to_owned()));
        assert_eq!(chosen("ff", Hexadecimal), Ok("255".to_owned()));
        assert_eq!(chosen("1e3", Hexadecimal), Ok("483".to_owned()));
        assert_eq!(chosen("10", Binary), Ok("2".to_owned()));
        assert_eq!(chosen("0b10", Binary), Ok("2".to_owned()));
        assert_eq!(chosen("017", Octal), Ok("15".to_owned()));
        assert_eq!(
            chosen("0x1", Decimal),
            Err(NumberError::WrongDigit {
                digit: "x".to_owned(),
                base: Decimal,
                position: 2,
                try_base: None
            })
        );
        assert_eq!(
            chosen("0x+1", Hexadecimal),
            Err(NumberError::SignAfterPrefix(Hexadecimal))
        );
    }

    #[test]
    fn a_wrong_digit_is_named_with_its_position() {
        assert_eq!(
            error("ff"),
            NumberError::WrongDigit {
                digit: "f".to_owned(),
                base: Decimal,
                position: 1,
                try_base: Some(Hexadecimal)
            }
        );
        assert_eq!(
            error("ff").to_string(),
            "\"f\" at character 1 does not fit in decimal. Switch to hexadecimal to read it"
        );
        assert_eq!(
            error(" -0b10 2").to_string(),
            "\"2\" at character 8 does not fit in binary"
        );
        assert_eq!(
            error("0o8").to_string(),
            "\"8\" at character 3 does not fit in octal"
        );
        assert_eq!(
            error("12cafe\u{301}").to_string(),
            "\"c\" at character 3 does not fit in decimal"
        );
        assert_eq!(
            error("1e\u{301}2").to_string(),
            "\"e\u{301}\" at character 2 does not fit in decimal"
        );
        assert!(matches!(
            error("--5"),
            NumberError::WrongDigit { position: 2, .. }
        ));
        assert!(matches!(
            error("1\n2"),
            NumberError::WrongDigit { position: 2, .. }
        ));
        assert!(matches!(
            error("٣"),
            NumberError::WrongDigit { position: 1, .. }
        ));
        for text in ["-", "+", "0x", "0b ", "_", "- _"] {
            assert_eq!(error(text), NumberError::NoDigits, "{text}");
        }
        assert_eq!(error(""), NumberError::Empty);
        assert_eq!(error(" \n"), NumberError::Empty);
    }

    #[test]
    fn a_character_that_cannot_be_seen_is_named_by_its_code() {
        for (text, code, position) in [
            ("12\u{200b}34", "<U+200B>", 3),
            ("12\u{202e}34", "<U+202E>", 3),
            ("1\u{feff}2", "<U+FEFF>", 2),
            ("1\n2", "<U+000A>", 2),
            ("1\r\n2", "<U+000D><U+000A>", 2),
            // This one joins the digit before it.
            ("12\u{200d}3", "2<U+200D>", 2),
        ] {
            assert_eq!(
                error(text).to_string(),
                format!("\"{code}\" at character {position} does not fit in decimal")
            );
        }
    }

    #[test]
    fn hidden_characters_around_a_number_are_ignored() {
        for text in ["\u{feff}1234", "\u{200e}1234\u{202c}", " \u{200b} 1234\0\n"] {
            assert_eq!(decimal(text), "1234", "{text:?}");
        }
        assert_eq!(error("\u{feff}"), NumberError::Empty);
        assert!(matches!(
            error("\u{feff}12x4\u{200b}"),
            NumberError::WrongDigit { position: 4, .. }
        ));
    }

    #[test]
    fn hidden_characters_are_those_of_unicode() {
        let unicode =
            regex::Regex::new(r"[\p{White_Space}\p{Cc}\p{Default_Ignorable_Code_Point}]").unwrap();
        for character in '\0'..=char::MAX {
            let expected = unicode.is_match(character.encode_utf8(&mut [0; 4]));
            assert_eq!(is_hidden(character), expected, "{character:?}");
        }
        assert_eq!(with_codes("a b\u{a0}c\u{e0001}"), "a b<U+00A0>c<U+E0001>");
    }

    #[test]
    fn only_whole_numbers_are_read() {
        assert_eq!(error("1.5"), NumberError::Fraction { position: 2 });
        assert_eq!(error("-1,000.5"), NumberError::Fraction { position: 7 });
        assert_eq!(error("0x1.8"), NumberError::Fraction { position: 4 });
        assert_eq!(
            error("1e3"),
            NumberError::Scientific {
                try_base: Some(Hexadecimal)
            }
        );
        assert_eq!(error("-1.5E+3"), NumberError::Scientific { try_base: None });
        assert!(matches!(
            error("1e"),
            NumberError::WrongDigit { position: 2, .. }
        ));
    }

    #[test]
    fn a_leading_zero_stays_decimal_and_is_mentioned() {
        assert_eq!(decimal("017"), "17");
        assert_eq!(read("017").notes, [NumberNote::LeadingZero]);
        assert_eq!(read("-00017").notes, [NumberNote::LeadingZero]);
        // These mean the same in both bases, or are no octal numbers.
        for text in ["0", "007", "018", "17", "0x017", "0o17"] {
            assert_eq!(read(text).notes, [], "{text}");
        }
        assert_eq!(convert_number("017", Some(Decimal)).unwrap().notes, []);
    }

    #[test]
    fn digits_can_be_grouped() {
        for text in [
            "1_000_000",
            "1 000 000",
            "1\u{202f}000\u{a0}000",
            "1,000,000",
            "10,00,000",
        ] {
            assert_eq!(decimal(text), "1000000", "{text}");
        }
        assert_eq!(decimal("0xffff_0000"), "4294901760");
        assert_eq!(decimal("0b1111 0000"), "240");
        for text in [
            "1,5", "1,0000", ",100", "1000,000", "1,,000", "1,000,", "1,0,000",
        ] {
            assert_eq!(error(text), NumberError::CommaGroups, "{text}");
        }
        assert_eq!(
            error("0xf,fff"),
            NumberError::CommaOutsideDecimal { position: 4 }
        );
    }

    #[test]
    fn long_binary_numbers_are_grouped_on_screen_only() {
        assert_eq!(read("255").binary.shown, "0b11111111");
        assert_eq!(read("256").binary.shown, "0b1 0000 0000");
        assert_eq!(read("256").binary.copy, "0b100000000");
        assert_eq!(read("-4095").binary.shown, "-0b1111 1111 1111");
    }

    #[test]
    fn zero_has_no_sign() {
        for text in ["0", "-0", "-0x0", "+00"] {
            let zero = read(text);
            assert_eq!(zero.decimal, "0", "{text}");
            assert_eq!(zero.hexadecimal, "0x0", "{text}");
            assert_eq!(zero.binary.copy, "0b0", "{text}");
        }
    }

    #[test]
    fn a_fixed_width_shows_twos_complement() {
        let view = |text, width| twos_complement(&read(text).value, width);
        let hexadecimal = |text, width| view(text, width).map(|view| view.hexadecimal);
        assert_eq!(hexadecimal("-1", Width::Bits64), Ok("f".repeat(16)));
        assert_eq!(hexadecimal("-128", Width::Bits8), Ok("80".to_owned()));
        assert_eq!(hexadecimal("127", Width::Bits8), Ok("7f".to_owned()));
        assert_eq!(hexadecimal("5", Width::Bits32), Ok("00000005".to_owned()));
        assert_eq!(
            view("-2", Width::Bits16).unwrap().binary.shown,
            "1111 1111 1111 1110"
        );
        for (text, width) in [
            ("128", Width::Bits8),
            ("-129", Width::Bits8),
            ("32768", Width::Bits16),
            ("-2147483649", Width::Bits32),
            ("9223372036854775808", Width::Bits64),
        ] {
            assert_eq!(view(text, width), Err(NumberError::DoesNotFit { width }));
        }
        assert_eq!(
            NumberError::DoesNotFit {
                width: Width::Bits8
            }
            .to_string(),
            "Only -128 to 127 fit in the 8-bit view. Choose more bits"
        );
    }

    #[test]
    fn the_limit_is_on_the_value() {
        let largest = read(&"9".repeat(10_000));
        assert_eq!(largest.binary.copy.len(), 2 + 33_220);
        assert_eq!(largest.octal.len(), 2 + 11_074);
        assert_eq!(largest.hexadecimal.len(), 2 + 8_305);
        for text in [&largest.binary.copy, &largest.octal, &largest.hexadecimal] {
            assert_eq!(read(text).value, largest.value);
        }
        let next: BigInt = &largest.value + 1;
        for text in [
            written(&next, Binary),
            written(&next, Octal),
            written(&next, Decimal),
            written(&-next, Hexadecimal),
            "9".repeat(5_000_000),
        ] {
            assert_eq!(error(&text), NumberError::TooLong);
        }
        assert_eq!(decimal(&format!("{}7", "0".repeat(100_000))), "7");
    }

    proptest! {
        #[test]
        fn every_text_converts_back(value in any::<i128>()) {
            let number = read(&value.to_string());
            prop_assert_eq!(&number.decimal, &value.to_string());
            let sign = if value < 0 { "-" } else { "" };
            let size = value.unsigned_abs();
            prop_assert_eq!(&number.binary.copy, &format!("{sign}{size:#b}"));
            prop_assert_eq!(&number.octal, &format!("{sign}{size:#o}"));
            prop_assert_eq!(&number.hexadecimal, &format!("{sign}{size:#x}"));
            for text in [
                &number.binary.copy,
                &number.binary.shown,
                &number.octal,
                &number.hexadecimal,
            ] {
                prop_assert_eq!(&read(text).value, &number.value);
            }
        }

        #[test]
        fn long_numbers_convert_back(digits in "-?[1-9][0-9]{200,2000}") {
            let number = read(&digits);
            prop_assert_eq!(&number.decimal, &digits);
            for text in [&number.binary.shown, &number.octal, &number.hexadecimal] {
                prop_assert_eq!(&decimal(text), &digits);
            }
        }

        #[test]
        fn a_fixed_width_agrees_with_the_integer_types(value in any::<i64>()) {
            let hexadecimal = |value: i64, width| {
                twos_complement(&BigInt::from(value), width).map(|view| view.hexadecimal)
            };
            let [a, b, c, d, ..] = value.to_le_bytes();
            let (small, short, long) = (
                i8::from_le_bytes([a]),
                i16::from_le_bytes([a, b]),
                i32::from_le_bytes([a, b, c, d]),
            );
            prop_assert_eq!(hexadecimal(small.into(), Width::Bits8)?, format!("{small:02x}"));
            prop_assert_eq!(hexadecimal(short.into(), Width::Bits16)?, format!("{short:04x}"));
            prop_assert_eq!(hexadecimal(long.into(), Width::Bits32)?, format!("{long:08x}"));
            prop_assert_eq!(hexadecimal(value, Width::Bits64)?, format!("{value:016x}"));
        }

        #[test]
        fn no_text_panics(text in any::<String>(), number in "[-+]?0?[box]?[ 0-9a-fA-F_,.+-]{0,20}") {
            for base in [None, Some(Binary), Some(Octal), Some(Decimal), Some(Hexadecimal)] {
                let _ = convert_number(&text, base);
                let _ = convert_number(&number, base);
            }
        }

        /// A suggestion is only made if it works.
        #[test]
        fn a_suggested_base_reads_the_text(text in "[0-9a-f_ ]{1,12}") {
            if let Err(
                NumberError::WrongDigit { try_base: Some(base), .. }
                | NumberError::Scientific { try_base: Some(base) },
            ) = convert_number(&text, None)
            {
                prop_assert!(convert_number(&text, Some(base)).is_ok());
            }
        }
    }
}
