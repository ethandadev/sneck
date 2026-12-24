//! Action 20: Convert a color.
//!
//! Reads hex, `rgb()`, `hsl()`, `oklch()` and color names in the syntax of CSS
//! Color 4, and writes the color in the first four. The syntax, limits,
//! formulas, matrices and names come from <https://www.w3.org/TR/css-color-4/>.

use std::fmt;

use unicode_segmentation::UnicodeSegmentation;

use super::a022_convert_number_bases::is_hidden;

/// In bytes. Far more than any color needs.
const LONGEST: usize = 500;

/// Every formula stays finite up to here, with either sign.
const LARGEST_NUMBER: f64 = 1_000_000.0;

/// For saturation and lightness in HSL. Their product decides how large the
/// OKLCH numbers get, and those have to stay below `LARGEST_NUMBER`.
const LARGEST_HSL_PERCENTAGE: f64 = 10_000.0;

/// How far past 0 to 1 a channel may be before the color counts as outside
/// sRGB. The decimals shown for OKLCH can put a color from the edge of sRGB
/// 0.00031 past it. One step of an 8-bit channel is 0.0039.
const EDGE: f64 = 0.0005;

/// A color exactly as it was given. Rounding happens only when it is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Red, green and blue with the sRGB curve. sRGB covers 0 to 1.
    srgb: [f64; 3],
    oklch: Oklch,
    alpha: f64,
    limited: bool,
    /// It was written in hex with transparency, even if that made it solid.
    alpha_digits: bool,
}

/// Lightness from 0 to 1, chroma from 0, and hue in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Oklch {
    lightness: f64,
    chroma: f64,
    hue: f64,
}

/// One color in every format. If it is outside sRGB, `oklch` is still the color
/// that was given, and the other three are the close match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorFormats {
    pub hex: String,
    pub rgb: String,
    pub hsl: String,
    pub oklch: String,
    pub notes: Vec<ColorNote>,
}

/// Something to know about a result. Its text is for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorNote {
    OutsideSrgb(CloseMatch),
    /// CSS moves some values that are past their limit, such as 300 in `rgb()`.
    Limited,
    TransparencyLast,
}

/// How a color outside sRGB was brought back in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseMatch {
    LessChroma,
    White,
    Black,
}

impl fmt::Display for ColorNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutsideSrgb(CloseMatch::LessChroma) => {
                "This color is outside sRGB. Hex, RGB and HSL show a close match with the same OKLCH lightness and hue, but less chroma"
            }
            Self::OutsideSrgb(CloseMatch::White) => {
                "This color is outside sRGB and at least as light as white. Hex, RGB and HSL show white"
            }
            Self::OutsideSrgb(CloseMatch::Black) => {
                "This color is outside sRGB and at least as dark as black. Hex, RGB and HSL show black"
            }
            Self::Limited => "A value was past its limit, so the limit is used, as in CSS",
            Self::TransparencyLast => {
                "In hex, the transparency comes last here. Some platforms put it first"
            }
        })
    }
}

/// Why a text is not a color. Positions count visible characters from 1.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ColorError {
    #[error("Type a color, such as #3B82F6, rgb(59 130 246) or teal")]
    Empty,
    #[error(
        "This is not a color. Try #3B82F6, rgb(59 130 246), hsl(217.2 91.2% 59.8%), oklch(0.62308 0.18801 259.815) or a CSS name such as teal"
    )]
    NotAColor,
    #[error("A hex color has 3, 4, 6 or 8 digits. This one has {digits}")]
    HexLength { digits: usize },
    #[error("Character {position} is not a hex digit. Use 0 to 9 and A to F")]
    HexDigit { position: usize },
    #[error("{name}() cannot be read here. Use hex, rgb(), hsl(), oklch() or a CSS name")]
    OtherFunction { name: String },
    #[error("{function}() needs three values, as in {}", .function.example())]
    ValueCount { function: Function },
    #[error("Separate the values as in {}", .function.example())]
    Separators { function: Function },
    #[error("With commas, rgb() takes only numbers or only percentages")]
    MixedRgb,
    #[error("With commas, hsl() needs a % sign after saturation and lightness")]
    MissingPercent,
    #[error("The value at character {position} is the wrong kind for {function}()")]
    WrongKind { function: Function, position: usize },
    #[error("Character {position} does not belong in a color")]
    Unexpected { position: usize },
    #[error("The number at character {position} is too large for a color")]
    TooLarge { position: usize },
    #[error("Add a closing parenthesis at the end")]
    Unclosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    Rgb,
    Hsl,
    Oklch,
}

impl Function {
    fn example(self) -> &'static str {
        match self {
            Self::Rgb => "rgb(59 130 246) or rgb(59 130 246 / 50%)",
            Self::Hsl => "hsl(217.2 91.2% 59.8%) or hsl(217.2 91.2% 59.8% / 50%)",
            Self::Oklch => "oklch(0.62308 0.18801 259.815) or oklch(0.62308 0.18801 259.815 / 50%)",
        }
    }
}

impl fmt::Display for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Rgb => "rgb",
            Self::Hsl => "hsl",
            Self::Oklch => "oklch",
        })
    }
}

/// Reads one color and writes it in every format.
pub fn convert_color(text: &str) -> Result<ColorFormats, ColorError> {
    read_color(text).map(|color| color.formats())
}

/// Reads one color. Hidden characters around it are ignored.
pub fn read_color(text: &str) -> Result<Color, ColorError> {
    let text = text.trim_end_matches(is_hidden);
    let trimmed = text.trim_start_matches(is_hidden);
    if trimmed.is_empty() {
        return Err(ColorError::Empty);
    }
    if text.len() > LONGEST {
        return Err(ColorError::NotAColor);
    }
    let start = text.len() - trimmed.len();
    if let Some(digits) = trimmed.strip_prefix('#') {
        return read_hex(text, digits, start + 1);
    }
    if let Some((name, _)) = trimmed.split_once('(') {
        return read_function(text, name, start);
    }
    if trimmed.eq_ignore_ascii_case("transparent") {
        return Ok(Color::from_rgba8([0, 0, 0, 0]));
    }
    if let Some((_, value)) = NAMES
        .iter()
        .find(|(name, _)| trimmed.eq_ignore_ascii_case(name))
    {
        let [_, red, green, blue] = value.to_be_bytes();
        return Ok(Color::from_rgba8([red, green, blue, 255]));
    }
    if trimmed.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return read_hex(text, trimmed, start);
    }
    Err(ColorError::NotAColor)
}

impl Color {
    /// Red, green, blue and alpha, from 0 to 255 each.
    pub fn from_rgba8([red, green, blue, alpha]: [u8; 4]) -> Self {
        let srgb = [red, green, blue].map(|channel| f64::from(channel) / 255.0);
        Self::from_srgb(srgb, f64::from(alpha) / 255.0)
    }

    fn from_srgb(srgb: [f64; 3], alpha: f64) -> Self {
        Self {
            srgb,
            oklch: Oklch::from_srgb(srgb),
            alpha,
            limited: false,
            alpha_digits: false,
        }
    }

    /// 0 is transparent and 1 is solid.
    pub fn alpha(&self) -> f64 {
        self.alpha
    }

    /// Whether a value was past its limit and the limit is used instead.
    pub fn is_limited(&self) -> bool {
        self.limited
    }

    /// How the color had to change to fit in sRGB. `None` if it fits already.
    pub fn close_match(&self) -> Option<CloseMatch> {
        let fits = |channel: &f64| (-EDGE..=1.0 + EDGE).contains(channel);
        if self.srgb.iter().all(fits) {
            None
        } else if self.oklch.lightness >= 1.0 {
            Some(CloseMatch::White)
        } else if self.oklch.lightness <= 0.0 {
            Some(CloseMatch::Black)
        } else {
            Some(CloseMatch::LessChroma)
        }
    }

    /// Red, green and blue with the sRGB curve, always from 0 to 1. A color
    /// outside sRGB gives its close match.
    pub fn channels(&self) -> [f64; 3] {
        // Colors that `EDGE` lets through can have a lightness of 0 or 1 too.
        let channels = if self.oklch.lightness >= 1.0 {
            [1.0; 3]
        } else if self.oklch.lightness <= 0.0 {
            [0.0; 3]
        } else if self.close_match().is_none() {
            self.srgb
        } else {
            self.oklch.with_less_chroma()
        };
        channels.map(|channel| channel.clamp(0.0, 1.0))
    }

    pub fn formats(&self) -> ColorFormats {
        let channels = self.channels();
        let bytes = channels.map(to_byte);
        let [red, green, blue] = bytes;
        let mut hex = hex_text(bytes);
        let mut alpha = String::new();
        let mut notes = Vec::new();
        if let Some(close_match) = self.close_match() {
            notes.push(ColorNote::OutsideSrgb(close_match));
        }
        if self.limited {
            notes.push(ColorNote::Limited);
        }
        let percent = alpha_percent(self.alpha);
        if percent != "100" {
            hex.push_str(&format!("{:02X}", to_byte(self.alpha)));
            alpha = format!(" / {percent}%");
        }
        if self.alpha_digits || !alpha.is_empty() {
            notes.push(ColorNote::TransparencyLast);
        }
        ColorFormats {
            hex,
            rgb: format!("rgb({red} {green} {blue}{alpha})"),
            hsl: format!("hsl({}{alpha})", hsl_text(channels)),
            oklch: format!("oklch({}{alpha})", self.oklch.text()),
            notes,
        }
    }
}

/// `#RRGGBB`.
pub(super) fn hex_text([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// Turns 0 to 1 into 0 to 255. Halves are rounded up, also those that an f64
/// holds as a little less, such as 103.49999999999999.
pub(super) fn to_byte(channel: f64) -> u8 {
    // A cast from f64 stops at the limits of u8.
    (channel * 255.0 + 1e-9).round() as u8
}

fn read_hex(text: &str, digits: &str, start: usize) -> Result<Color, ColorError> {
    if let Some(at) = digits.find(|digit: char| !digit.is_ascii_hexdigit()) {
        return Err(ColorError::HexDigit {
            position: position(text, start + at),
        });
    }
    let values: Vec<u8> = digits
        .chars()
        .filter_map(|digit| digit.to_digit(16))
        .filter_map(|digit| u8::try_from(digit).ok())
        .collect();
    let bytes = match *values.as_slice() {
        [r, g, b] => [r * 17, g * 17, b * 17, 255],
        [r, g, b, a] => [r, g, b, a].map(|digit| digit * 17),
        [r, r2, g, g2, b, b2] => [r * 16 + r2, g * 16 + g2, b * 16 + b2, 255],
        [r, r2, g, g2, b, b2, a, a2] => [r * 16 + r2, g * 16 + g2, b * 16 + b2, a * 16 + a2],
        _ => {
            return Err(ColorError::HexLength {
                digits: values.len(),
            });
        }
    };
    let mut color = Color::from_rgba8(bytes);
    color.alpha_digits = matches!(values.len(), 4 | 8);
    Ok(color)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Value {
    Number(f64),
    Percent(f64),
    /// In degrees.
    Angle(f64),
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Value(Value),
    Comma,
    Slash,
    Close,
}

/// A value and its position in the text.
type Placed = (Value, usize);

fn read_function(text: &str, name: &str, start: usize) -> Result<Color, ColorError> {
    let function = match name.to_ascii_lowercase().as_str() {
        "rgb" | "rgba" => Function::Rgb,
        "hsl" | "hsla" => Function::Hsl,
        "oklch" => Function::Oklch,
        other => {
            let is_name = other.starts_with(|first: char| first.is_ascii_lowercase())
                && other
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
            return Err(if is_name && other.len() <= 20 {
                ColorError::OtherFunction {
                    name: other.to_owned(),
                }
            } else {
                ColorError::NotAColor
            });
        }
    };

    let mut tokens = read_tokens(text, start + name.len() + 1)?;
    let Some(close) = tokens.iter().position(|(token, _)| *token == Token::Close) else {
        return Err(ColorError::Unclosed);
    };
    if let Some(&(_, position)) = tokens.get(close + 1) {
        return Err(ColorError::Unexpected { position });
    }
    tokens.truncate(close);

    let shape: String = tokens
        .iter()
        .map(|(token, _)| match token {
            Token::Value(_) => 'v',
            Token::Comma => ',',
            Token::Slash => '/',
            Token::Close => ')',
        })
        .collect();
    let values: Vec<Placed> = tokens
        .iter()
        .filter_map(|(token, position)| match token {
            Token::Value(value) => Some((*value, *position)),
            _ => None,
        })
        .collect();
    let commas = match shape.as_str() {
        "vvv" | "vvv/v" => false,
        "v,v,v" | "v,v,v,v" if function != Function::Oklch => true,
        _ if matches!(values.len(), 3 | 4) => return Err(ColorError::Separators { function }),
        _ => return Err(ColorError::ValueCount { function }),
    };
    let (parts, alpha) = match *values.as_slice() {
        [a, b, c] => ([a, b, c], None),
        [a, b, c, alpha] => ([a, b, c], Some(alpha)),
        _ => return Err(ColorError::ValueCount { function }),
    };

    let mut limited = false;
    let alpha = match alpha {
        None => 1.0,
        Some((Value::Missing, position)) if commas => {
            return Err(ColorError::WrongKind { function, position });
        }
        Some(alpha) => limit(scaled(alpha, 1.0, 1.0, function)?, 0.0, 1.0, &mut limited),
    };
    let mut color = match function {
        Function::Rgb => read_rgb(parts, commas, alpha, &mut limited)?,
        Function::Hsl => read_hsl(parts, commas, alpha, &mut limited)?,
        Function::Oklch => read_oklch(parts, alpha, &mut limited)?,
    };
    color.limited = limited;
    Ok(color)
}

fn read_rgb(
    parts: [Placed; 3],
    commas: bool,
    alpha: f64,
    limited: &mut bool,
) -> Result<Color, ColorError> {
    let function = Function::Rgb;
    if commas {
        let mut percentages = 0;
        for (value, position) in parts {
            match value {
                Value::Number(_) => {}
                Value::Percent(_) => percentages += 1,
                _ => return Err(ColorError::WrongKind { function, position }),
            }
        }
        if matches!(percentages, 1 | 2) {
            return Err(ColorError::MixedRgb);
        }
    }
    let [red, green, blue] = parts;
    let mut channel = |part| -> Result<f64, ColorError> {
        let value = scaled(part, 1.0 / 255.0, 1.0, function)?;
        Ok(limit(value, 0.0, 1.0, limited))
    };
    let srgb = [channel(red)?, channel(green)?, channel(blue)?];
    Ok(Color::from_srgb(srgb, alpha))
}

fn read_hsl(
    [hue, saturation, lightness]: [Placed; 3],
    commas: bool,
    alpha: f64,
    limited: &mut bool,
) -> Result<Color, ColorError> {
    let function = Function::Hsl;
    if commas {
        for (value, position) in [hue, saturation, lightness] {
            if value == Value::Missing {
                return Err(ColorError::WrongKind { function, position });
            }
        }
        for (value, _) in [saturation, lightness] {
            if matches!(value, Value::Number(_)) {
                return Err(ColorError::MissingPercent);
            }
        }
    }
    for (value, position) in [saturation, lightness] {
        if let Value::Number(size) | Value::Percent(size) = value
            && size.abs() > LARGEST_HSL_PERCENTAGE
        {
            return Err(ColorError::TooLarge { position });
        }
    }
    let hue = degrees(hue, function)?;
    let saturation = scaled(saturation, 0.01, 1.0, function)?;
    let saturation = limit(saturation, 0.0, f64::INFINITY, limited);
    let lightness = scaled(lightness, 0.01, 1.0, function)?;

    // Each channel is the lightness plus or minus up to `reach`, by how far the
    // hue is from that channel's own place on the circle, in steps of 30 degrees.
    let reach = saturation * lightness.min(1.0 - lightness);
    let srgb = [0.0, 8.0, 4.0].map(|offset| {
        let step = (offset + hue / 30.0) % 12.0;
        lightness - reach * (step - 3.0).min(9.0 - step).clamp(-1.0, 1.0)
    });
    Ok(Color::from_srgb(srgb, alpha))
}

fn read_oklch(
    [lightness, chroma, hue]: [Placed; 3],
    alpha: f64,
    limited: &mut bool,
) -> Result<Color, ColorError> {
    let function = Function::Oklch;
    let lightness = scaled(lightness, 1.0, 1.0, function)?;
    let chroma = scaled(chroma, 1.0, 0.4, function)?;
    let oklch = Oklch {
        lightness: limit(lightness, 0.0, 1.0, limited),
        chroma: limit(chroma, 0.0, f64::INFINITY, limited),
        hue: degrees(hue, function)?,
    };
    Ok(Color {
        srgb: oklch.to_srgb(),
        oklch,
        alpha,
        limited: false,
        alpha_digits: false,
    })
}

/// Reads a value that is a plain number times `number`, or a percentage where
/// 100% is `full`.
fn scaled(
    (value, position): Placed,
    number: f64,
    full: f64,
    function: Function,
) -> Result<f64, ColorError> {
    match value {
        Value::Number(value) => Ok(value * number),
        Value::Percent(value) => Ok(value / 100.0 * full),
        Value::Missing => Ok(0.0),
        Value::Angle(_) => Err(ColorError::WrongKind { function, position }),
    }
}

fn degrees((value, position): Placed, function: Function) -> Result<f64, ColorError> {
    match value {
        Value::Number(value) | Value::Angle(value) => Ok(value.rem_euclid(360.0)),
        Value::Missing => Ok(0.0),
        Value::Percent(_) => Err(ColorError::WrongKind { function, position }),
    }
}

fn limit(value: f64, lowest: f64, highest: f64, limited: &mut bool) -> f64 {
    *limited |= value < lowest || value > highest;
    value.clamp(lowest, highest)
}

/// Splits what follows the opening parenthesis. `start` and `at` are bytes.
fn read_tokens(text: &str, start: usize) -> Result<Vec<(Token, usize)>, ColorError> {
    let mut tokens = Vec::new();
    let mut at = start;
    while let Some(next) = text[at..].chars().next() {
        let position = position(text, at);
        let (token, length) = match next {
            _ if next.is_whitespace() => {
                at += next.len_utf8();
                continue;
            }
            ',' => (Token::Comma, 1),
            '/' => (Token::Slash, 1),
            ')' => (Token::Close, 1),
            _ => {
                let (value, length) = read_value(&text[at..], position)?;
                (Token::Value(value), length)
            }
        };
        tokens.push((token, position));
        at += length;
    }
    Ok(tokens)
}

/// Reads one number with its unit, or `none`, and gives its length in bytes.
fn read_value(rest: &str, position: usize) -> Result<(Value, usize), ColorError> {
    let number = number_length(rest);
    let unit = letters(&rest[number..]);
    let length = number + unit.len();
    if number == 0 {
        return if unit.eq_ignore_ascii_case("none") {
            Ok((Value::Missing, length))
        } else {
            Err(ColorError::Unexpected { position })
        };
    }
    let value: f64 = rest[..number]
        .parse()
        .map_err(|_| ColorError::Unexpected { position })?;
    if value.abs() > LARGEST_NUMBER {
        return Err(ColorError::TooLarge { position });
    }
    if rest[number..].starts_with('%') {
        return Ok((Value::Percent(value), number + 1));
    }
    let value = match unit.to_ascii_lowercase().as_str() {
        "" => Value::Number(value),
        "deg" => Value::Angle(value),
        "grad" => Value::Angle(value * 0.9),
        "rad" => Value::Angle(value.to_degrees()),
        "turn" => Value::Angle(value * 360.0),
        _ => {
            return Err(ColorError::Unexpected {
                position: position + number,
            });
        }
    };
    Ok((value, length))
}

/// The length of a CSS number at the start of `text`: a sign, digits, a point
/// with digits after it, and an exponent. 0 if there is none.
fn number_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes
            .iter()
            .skip(from)
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    let sign = |at: usize| usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));

    let mut end = sign(0);
    let whole = digits(end);
    end += whole;
    let mut decimals = 0;
    if bytes.get(end) == Some(&b'.') {
        decimals = digits(end + 1);
        if decimals > 0 {
            end += 1 + decimals;
        }
    }
    if whole + decimals == 0 {
        return 0;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let exponent = end + 1 + sign(end + 1);
        if digits(exponent) > 0 {
            end = exponent + digits(exponent);
        }
    }
    end
}

fn letters(text: &str) -> &str {
    let end = text
        .find(|letter: char| !letter.is_ascii_alphabetic())
        .unwrap_or(text.len());
    &text[..end]
}

/// Which visible character of `text`, counted from 1, holds the byte `at`.
fn position(text: &str, at: usize) -> usize {
    text.grapheme_indices(true)
        .take_while(|(start, _)| *start <= at)
        .count()
}

// The digits are those of the specification, a few more than f64 can keep.
#[expect(clippy::excessive_precision)]
mod matrices {
    pub const SRGB_TO_XYZ: [[f64; 3]; 3] = [
        [506752.0 / 1228815.0, 87881.0 / 245763.0, 12673.0 / 70218.0],
        [87098.0 / 409605.0, 175762.0 / 245763.0, 12673.0 / 175545.0],
        [7918.0 / 409605.0, 87881.0 / 737289.0, 1001167.0 / 1053270.0],
    ];
    pub const XYZ_TO_SRGB: [[f64; 3]; 3] = [
        [12831.0 / 3959.0, -329.0 / 214.0, -1974.0 / 3959.0],
        [
            -851781.0 / 878810.0,
            1648619.0 / 878810.0,
            36519.0 / 878810.0,
        ],
        [705.0 / 12673.0, -2585.0 / 12673.0, 705.0 / 667.0],
    ];
    pub const XYZ_TO_LMS: [[f64; 3]; 3] = [
        [0.8190224379967030, 0.3619062600528904, -0.1288737815209879],
        [0.0329836539323885, 0.9292868615863434, 0.0361446663506424],
        [0.0481771893596242, 0.2642395317527308, 0.6335478284694309],
    ];
    pub const LMS_TO_XYZ: [[f64; 3]; 3] = [
        [1.2268798758459243, -0.5578149944602171, 0.2813910456659647],
        [-0.0405757452148008, 1.1122868032803170, -0.0717110580655164],
        [-0.0763729366746601, -0.4214933324022432, 1.5869240198367816],
    ];
    pub const LMS_TO_OKLAB: [[f64; 3]; 3] = [
        [0.2104542683093140, 0.7936177747023054, -0.0040720430116193],
        [1.9779985324311684, -2.4285922420485799, 0.4505937096174110],
        [0.0259040424655478, 0.7827717124575296, -0.8086757549230774],
    ];
    pub const OKLAB_TO_LMS: [[f64; 3]; 3] = [
        [1.0, 0.3963377773761749, 0.2158037573099136],
        [1.0, -0.1055613458156586, -0.0638541728258133],
        [1.0, -0.0894841775298119, -1.2914855480194092],
    ];
}

fn times(matrix: &[[f64; 3]; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    matrix.map(|[a, b, c]| a * x + b * y + c * z)
}

/// Removes the sRGB curve. The curve is mirrored for negative values.
pub(super) fn to_linear(channel: f64) -> f64 {
    let size = channel.abs();
    let linear = if size <= 0.04045 {
        size / 12.92
    } else {
        ((size + 0.055) / 1.055).powf(2.4)
    };
    linear.copysign(channel)
}

fn from_linear(channel: f64) -> f64 {
    let size = channel.abs();
    let curved = if size <= 0.0031308 {
        size * 12.92
    } else {
        1.055 * size.powf(1.0 / 2.4) - 0.055
    };
    curved.copysign(channel)
}

impl Oklch {
    fn from_srgb(srgb: [f64; 3]) -> Self {
        let xyz = times(&matrices::SRGB_TO_XYZ, srgb.map(to_linear));
        let lms = times(&matrices::XYZ_TO_LMS, xyz);
        let [lightness, a, b] = times(&matrices::LMS_TO_OKLAB, lms.map(f64::cbrt));
        Self {
            lightness,
            chroma: a.hypot(b),
            hue: b.atan2(a).to_degrees().rem_euclid(360.0),
        }
    }

    fn to_srgb(self) -> [f64; 3] {
        let (sine, cosine) = self.hue.to_radians().sin_cos();
        let oklab = [self.lightness, self.chroma * cosine, self.chroma * sine];
        let lms = times(&matrices::OKLAB_TO_LMS, oklab);
        let xyz = times(&matrices::LMS_TO_XYZ, lms.map(|cone| cone.powi(3)));
        times(&matrices::XYZ_TO_SRGB, xyz).map(from_linear)
    }

    /// Keeps lightness and hue, and halves the range of chroma until the edge
    /// of sRGB is found as exactly as an f64 can hold it.
    fn with_less_chroma(self) -> [f64; 3] {
        let at = |chroma| Self { chroma, ..self }.to_srgb();
        let mut inside = 0.0;
        let mut outside = self.chroma;
        for _ in 0..80 {
            let middle = (inside + outside) / 2.0;
            if at(middle)
                .iter()
                .all(|channel| (0.0..=1.0).contains(channel))
            {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        at(inside)
    }

    fn text(self) -> String {
        let chroma = decimals(self.chroma, 5);
        let hue = hue_text(self.hue, 3, chroma == "0");
        format!("{} {chroma} {hue}", decimals(self.lightness, 5))
    }
}

/// The hue, saturation and lightness of channels from 0 to 1.
fn hsl_text(channels @ [red, green, blue]: [f64; 3]) -> String {
    let highest = channels.into_iter().fold(0.0, f64::max);
    let lowest = channels.into_iter().fold(1.0, f64::min);
    let spread = highest - lowest;
    let lightness = (highest + lowest) / 2.0;
    let shown_lightness = decimals(lightness * 100.0, 1);
    // White and black have no saturation. This close to them, dividing would
    // only blow up what rounding left over.
    let saturation = if matches!(shown_lightness.as_str(), "0" | "100") {
        0.0
    } else {
        let widest = 1.0 - (2.0 * lightness - 1.0).abs();
        (spread / widest).min(1.0)
    };
    let hue = if spread == 0.0 {
        0.0
    } else if highest == red {
        (green - blue) / spread * 60.0
    } else if highest == green {
        (blue - red) / spread * 60.0 + 120.0
    } else {
        (red - green) / spread * 60.0 + 240.0
    };
    let saturation = decimals(saturation * 100.0, 1);
    let hue = hue_text(hue.rem_euclid(360.0), 1, saturation == "0");
    format!("{hue} {saturation}% {shown_lightness}%")
}

/// A gray has no hue, which CSS writes as `none`.
fn hue_text(hue: f64, places: usize, gray: bool) -> String {
    if gray {
        return "none".to_owned();
    }
    let text = decimals(hue, places);
    if text == "360" { "0".to_owned() } else { text }
}

/// The shortest percentage that gives the same 8-bit value again if the alpha
/// is one, so 80 in hex is 50% and not 50.196%. Otherwise up to 3 decimals.
fn alpha_percent(alpha: f64) -> String {
    let steps = alpha * 255.0;
    let percent = alpha * 100.0;
    if (steps - steps.round()).abs() < 1e-9 {
        for places in 0..3 {
            let text = decimals(percent, places);
            let back = text.parse::<f64>().map(|shown| to_byte(shown / 100.0));
            if back == Ok(to_byte(alpha)) {
                return text;
            }
        }
    }
    decimals(percent, 3)
}

/// Rounds, then drops zeros at the end. Never writes a minus sign for zero.
fn decimals(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    let short = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if short == "-0" { "0" } else { short }.to_owned()
}

/// The 148 names of CSS Color 4, section 6.1.
#[rustfmt::skip]
const NAMES: [(&str, u32); 148] = [
    ("aliceblue", 0xF0F8FF),
    ("antiquewhite", 0xFAEBD7),
    ("aqua", 0x00FFFF),
    ("aquamarine", 0x7FFFD4),
    ("azure", 0xF0FFFF),
    ("beige", 0xF5F5DC),
    ("bisque", 0xFFE4C4),
    ("black", 0x000000),
    ("blanchedalmond", 0xFFEBCD),
    ("blue", 0x0000FF),
    ("blueviolet", 0x8A2BE2),
    ("brown", 0xA52A2A),
    ("burlywood", 0xDEB887),
    ("cadetblue", 0x5F9EA0),
    ("chartreuse", 0x7FFF00),
    ("chocolate", 0xD2691E),
    ("coral", 0xFF7F50),
    ("cornflowerblue", 0x6495ED),
    ("cornsilk", 0xFFF8DC),
    ("crimson", 0xDC143C),
    ("cyan", 0x00FFFF),
    ("darkblue", 0x00008B),
    ("darkcyan", 0x008B8B),
    ("darkgoldenrod", 0xB8860B),
    ("darkgray", 0xA9A9A9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xA9A9A9),
    ("darkkhaki", 0xBDB76B),
    ("darkmagenta", 0x8B008B),
    ("darkolivegreen", 0x556B2F),
    ("darkorange", 0xFF8C00),
    ("darkorchid", 0x9932CC),
    ("darkred", 0x8B0000),
    ("darksalmon", 0xE9967A),
    ("darkseagreen", 0x8FBC8F),
    ("darkslateblue", 0x483D8B),
    ("darkslategray", 0x2F4F4F),
    ("darkslategrey", 0x2F4F4F),
    ("darkturquoise", 0x00CED1),
    ("darkviolet", 0x9400D3),
    ("deeppink", 0xFF1493),
    ("deepskyblue", 0x00BFFF),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1E90FF),
    ("firebrick", 0xB22222),
    ("floralwhite", 0xFFFAF0),
    ("forestgreen", 0x228B22),
    ("fuchsia", 0xFF00FF),
    ("gainsboro", 0xDCDCDC),
    ("ghostwhite", 0xF8F8FF),
    ("gold", 0xFFD700),
    ("goldenrod", 0xDAA520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xADFF2F),
    ("grey", 0x808080),
    ("honeydew", 0xF0FFF0),
    ("hotpink", 0xFF69B4),
    ("indianred", 0xCD5C5C),
    ("indigo", 0x4B0082),
    ("ivory", 0xFFFFF0),
    ("khaki", 0xF0E68C),
    ("lavender", 0xE6E6FA),
    ("lavenderblush", 0xFFF0F5),
    ("lawngreen", 0x7CFC00),
    ("lemonchiffon", 0xFFFACD),
    ("lightblue", 0xADD8E6),
    ("lightcoral", 0xF08080),
    ("lightcyan", 0xE0FFFF),
    ("lightgoldenrodyellow", 0xFAFAD2),
    ("lightgray", 0xD3D3D3),
    ("lightgreen", 0x90EE90),
    ("lightgrey", 0xD3D3D3),
    ("lightpink", 0xFFB6C1),
    ("lightsalmon", 0xFFA07A),
    ("lightseagreen", 0x20B2AA),
    ("lightskyblue", 0x87CEFA),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xB0C4DE),
    ("lightyellow", 0xFFFFE0),
    ("lime", 0x00FF00),
    ("limegreen", 0x32CD32),
    ("linen", 0xFAF0E6),
    ("magenta", 0xFF00FF),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66CDAA),
    ("mediumblue", 0x0000CD),
    ("mediumorchid", 0xBA55D3),
    ("mediumpurple", 0x9370DB),
    ("mediumseagreen", 0x3CB371),
    ("mediumslateblue", 0x7B68EE),
    ("mediumspringgreen", 0x00FA9A),
    ("mediumturquoise", 0x48D1CC),
    ("mediumvioletred", 0xC71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xF5FFFA),
    ("mistyrose", 0xFFE4E1),
    ("moccasin", 0xFFE4B5),
    ("navajowhite", 0xFFDEAD),
    ("navy", 0x000080),
    ("oldlace", 0xFDF5E6),
    ("olive", 0x808000),
    ("olivedrab", 0x6B8E23),
    ("orange", 0xFFA500),
    ("orangered", 0xFF4500),
    ("orchid", 0xDA70D6),
    ("palegoldenrod", 0xEEE8AA),
    ("palegreen", 0x98FB98),
    ("paleturquoise", 0xAFEEEE),
    ("palevioletred", 0xDB7093),
    ("papayawhip", 0xFFEFD5),
    ("peachpuff", 0xFFDAB9),
    ("peru", 0xCD853F),
    ("pink", 0xFFC0CB),
    ("plum", 0xDDA0DD),
    ("powderblue", 0xB0E0E6),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xFF0000),
    ("rosybrown", 0xBC8F8F),
    ("royalblue", 0x4169E1),
    ("saddlebrown", 0x8B4513),
    ("salmon", 0xFA8072),
    ("sandybrown", 0xF4A460),
    ("seagreen", 0x2E8B57),
    ("seashell", 0xFFF5EE),
    ("sienna", 0xA0522D),
    ("silver", 0xC0C0C0),
    ("skyblue", 0x87CEEB),
    ("slateblue", 0x6A5ACD),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xFFFAFA),
    ("springgreen", 0x00FF7F),
    ("steelblue", 0x4682B4),
    ("tan", 0xD2B48C),
    ("teal", 0x008080),
    ("thistle", 0xD8BFD8),
    ("tomato", 0xFF6347),
    ("turquoise", 0x40E0D0),
    ("violet", 0xEE82EE),
    ("wheat", 0xF5DEB3),
    ("white", 0xFFFFFF),
    ("whitesmoke", 0xF5F5F5),
    ("yellow", 0xFFFF00),
    ("yellowgreen", 0x9ACD32),
];

#[cfg(test)]
mod tests;
