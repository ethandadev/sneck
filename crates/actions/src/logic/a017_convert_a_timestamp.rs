//! Action 17: Convert a timestamp.

use std::fmt;
use std::iter;
use std::ops::RangeInclusive;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime, Time};
use jiff::tz::{AmbiguousOffset, Offset, TimeZone, TimeZoneDatabase};
use thiserror::Error;

/// Longer text than this is not a timestamp or a date.
const MAX_CHARS: usize = 200;

/// What a Unix timestamp counts since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Seconds,
    Milliseconds,
    Microseconds,
    Nanoseconds,
}

impl Unit {
    /// In the order to offer them in the switch.
    pub const ALL: [Self; 4] = [
        Self::Seconds,
        Self::Milliseconds,
        Self::Microseconds,
        Self::Nanoseconds,
    ];

    /// The label that is always shown beside a converted number.
    pub fn label(self) -> String {
        format!("Read as {self}")
    }

    /// One unit is ten to this power nanoseconds.
    fn power(self) -> u32 {
        match self {
            Self::Seconds => 9,
            Self::Milliseconds => 6,
            Self::Microseconds => 3,
            Self::Nanoseconds => 0,
        }
    }

    /// Reads 100,000,000,000 and more as milliseconds, whatever the sign. This
    /// misreads milliseconds from 1966-10-31 to 1973-03-03 as seconds.
    fn assumed_for(number: &Decimal) -> Self {
        if number.whole_digits() >= 12 {
            Self::Milliseconds
        } else {
            Self::Seconds
        }
    }

    /// The unit that a present-day timestamp of this length has.
    fn suggested_for(number: &Decimal) -> Option<Self> {
        match number.whole_digits() {
            16 => Some(Self::Microseconds),
            19 => Some(Self::Nanoseconds),
            _ => None,
        }
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Seconds => "seconds",
            Self::Milliseconds => "milliseconds",
            Self::Microseconds => "microseconds",
            Self::Nanoseconds => "nanoseconds",
        })
    }
}

/// One instant, and the offset from UTC that its zone had at that instant.
///
/// It shows as `2026-12-23 09:00:00 (UTC-05:00), 2026-12-23 14:00:00 UTC`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    timestamp: Timestamp,
    offset: Offset,
}

impl Moment {
    pub(super) fn new(timestamp: Timestamp, zone: &TimeZone) -> Self {
        Self {
            timestamp,
            offset: zone.to_offset(timestamp),
        }
    }

    pub fn instant(&self) -> Timestamp {
        self.timestamp
    }

    /// The date and time in the zone, such as `2026-12-23 09:00:00 (UTC-05:00)`.
    pub fn local(&self) -> String {
        let time = show(self.offset.to_datetime(self.timestamp));
        format!("{time} (UTC{})", show_offset(self.offset))
    }

    /// The date and time in UTC, such as `2026-12-23 14:00:00 UTC`.
    pub fn utc(&self) -> String {
        format!("{} UTC", show(Offset::UTC.to_datetime(self.timestamp)))
    }

    /// The Unix timestamp, exact and with no zeros at the end of a fraction.
    pub fn timestamp(&self, unit: Unit) -> String {
        let nanoseconds = self.timestamp.as_nanosecond();
        let sign = if nanoseconds < 0 { "-" } else { "" };
        let scale = 10_u128.pow(unit.power());
        let whole = nanoseconds.unsigned_abs() / scale;
        let rest = nanoseconds.unsigned_abs() % scale;
        format!("{sign}{whole}{}", show_fraction(rest, unit.power()))
    }
}

impl fmt::Display for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, {}", self.local(), self.utc())
    }
}

/// Years before 0000 get the six digits that ISO 8601 asks for.
fn show(time: DateTime) -> String {
    let year = match time.year() {
        year @ ..0 => format!("-{:06}", year.unsigned_abs()),
        year => format!("{year:04}"),
    };
    format!(
        "{year}-{:02}-{:02} {}",
        time.month(),
        time.day(),
        show_time(time)
    )
}

fn show_time(time: DateTime) -> String {
    let fraction = show_fraction(time.subsec_nanosecond().unsigned_abs().into(), 9);
    format!(
        "{:02}:{:02}:{:02}{fraction}",
        time.hour(),
        time.minute(),
        time.second()
    )
}

/// `part` counts units of ten to the power of minus `digits`.
fn show_fraction(part: u128, digits: u32) -> String {
    if part == 0 {
        return String::new();
    }
    let fraction = format!(".{part:0width$}", width = digits as usize);
    fraction.trim_end_matches('0').to_owned()
}

/// Such as `-05:00`. Offsets from before time zones existed also have seconds.
fn show_offset(offset: Offset) -> String {
    let sign = if offset.is_negative() { '-' } else { '+' };
    let seconds = offset.seconds().unsigned_abs();
    let text = format!("{sign}{:02}:{:02}", seconds / 3600, seconds / 60 % 60);
    match seconds % 60 {
        0 => text,
        rest => format!("{text}:{rest:02}"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The input was a timestamp. Always show the unit, and let it be switched.
    FromNumber { unit: Unit, moment: Moment },
    /// The input was a date.
    FromDate {
        /// One, or two in order if this local time happens twice.
        moments: Vec<Moment>,
        note: Option<Note>,
    },
    /// The order of day and month is not clear. Each choice is input that can be
    /// converted, such as `2026-03-04 09:00`.
    Ask { choices: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    HappensTwice,
    /// A date was typed with no time, and its first moment is not midnight.
    ClocksWentForward {
        first: DateTime,
    },
    LeapSecond,
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HappensTwice => {
                f.write_str("This time happens twice, because the clocks went back.")
            }
            Self::ClocksWentForward { first } => write!(
                f,
                "The clocks went forward, so this day starts at {}.",
                show_time(*first)
            ),
            Self::LeapSecond => {
                f.write_str("Unix time has no leap seconds, so second 60 is read as second 59.")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TimestampError {
    #[error("Type a timestamp such as 1798034400, or a date such as 2026-12-23 09:00.")]
    Empty,
    #[error(
        "This is not a timestamp or a date. \
         Type a number such as 1798034400, or a date such as 2026-12-23 09:00."
    )]
    NotUnderstood,
    #[error("This is too long to be a timestamp or a date. Paste only the timestamp or the date.")]
    TooLong,
    #[error("This date does not exist. Check the month and the day.")]
    NoSuchDate,
    #[error("This time does not exist. Use 00:00:00 to 23:59:59.")]
    NoSuchTime,
    #[error(
        "This local time does not exist in {zone}. \
         The clocks jump from {} to {}, so type a time outside that gap.",
        show(*.from),
        show(*.to)
    )]
    Skipped {
        zone: String,
        from: DateTime,
        to: DateTime,
    },
    #[error(
        "{}, this is outside the years -9999 to 9999, or within two days of either end. {}",
        .unit.label(),
        advice(*.suggested)
    )]
    NumberOutOfRange {
        unit: Unit,
        /// The unit to offer, if the length of the number suggests one.
        suggested: Option<Unit>,
    },
    #[error("This is outside the years -9999 to 9999, or within two days of either end.")]
    DateOutOfRange,
    #[error("Sneck does not know the time zone {0}. Update Sneck or choose another time zone.")]
    UnknownZone(String),
}

fn advice(suggested: Option<Unit>) -> String {
    match suggested {
        Some(unit) => format!("Try {unit} instead."),
        None => "Check the number or try another unit.".to_owned(),
    }
}

/// Converts a Unix timestamp to a date, or a date to a Unix timestamp.
///
/// `unit` is the one the person switched to. Without it, the size of the number
/// decides. `zone` is the name of the system's time zone now, such as
/// `America/New_York`. Read it again for every call, because it can change. The
/// rules of the zone come from the data built into the app.
///
/// Digits after the ninth of a fraction of a second are dropped.
pub fn convert(input: &str, unit: Option<Unit>, zone: &str) -> Result<Answer, TimestampError> {
    let zone = bundled_zone(zone).ok_or_else(|| TimestampError::UnknownZone(zone.to_owned()))?;
    let input = input.trim();
    if input.is_empty() {
        return Err(TimestampError::Empty);
    }
    if is_too_long(input) {
        return Err(TimestampError::TooLong);
    }
    // Spreadsheets shorten long numbers to forms such as 1.79803E+12, which have
    // lost digits.
    match Decimal::read(input).filter(|_| !input.contains(['e', 'E'])) {
        Some(number) => from_number(&number, unit, &zone),
        None => from_date(input, &zone),
    }
}

fn is_too_long(text: &str) -> bool {
    text.chars().nth(MAX_CHARS).is_some()
}

/// `None` for a name the built-in data does not have, and for `Etc/Unknown`.
pub(super) fn bundled_zone(name: &str) -> Option<TimeZone> {
    TimeZoneDatabase::bundled()
        .get(name)
        .ok()
        .filter(|zone| !zone.is_unknown())
}

fn from_number(
    number: &Decimal,
    unit: Option<Unit>,
    zone: &TimeZone,
) -> Result<Answer, TimestampError> {
    let unit = unit.unwrap_or_else(|| Unit::assumed_for(number));
    match number.timestamp(unit) {
        Some(timestamp) => Ok(Answer::FromNumber {
            unit,
            moment: Moment::new(timestamp, zone),
        }),
        None => Err(TimestampError::NumberOutOfRange {
            unit,
            suggested: Unit::suggested_for(number).filter(|&suggested| suggested != unit),
        }),
    }
}

fn from_date(input: &str, zone: &TimeZone) -> Result<Answer, TimestampError> {
    if let Some(choices) = choices(input)? {
        return Ok(Answer::Ask { choices });
    }
    let (date, clock) = read_date(input)?;
    let Some(clock) = clock else {
        return first_moment(date, zone);
    };
    let time = date.to_datetime(clock.time);
    let (moments, mut note) = match clock.offset {
        Some(offset) => (vec![at_offset(time, offset, zone)?], None),
        None => at_local_time(time, zone)?,
    };
    if clock.leap_second {
        // Leap seconds are only ever added at the end of a month in UTC.
        let utc = Offset::UTC.to_datetime(moments[0].timestamp);
        let last_day = utc.date() == utc.date().last_of_month();
        if !last_day || (utc.hour(), utc.minute()) != (23, 59) {
            return Err(TimestampError::NoSuchTime);
        }
        note = Some(Note::LeapSecond);
    }
    Ok(Answer::FromDate { moments, note })
}

fn at_offset(time: DateTime, offset: Offset, zone: &TimeZone) -> Result<Moment, TimestampError> {
    offset
        .to_timestamp(time)
        .map(|timestamp| Moment::new(timestamp, zone))
        .map_err(|_| TimestampError::DateOutOfRange)
}

fn at_local_time(
    time: DateTime,
    zone: &TimeZone,
) -> Result<(Vec<Moment>, Option<Note>), TimestampError> {
    match zone.to_ambiguous_timestamp(time).offset() {
        AmbiguousOffset::Unambiguous { offset } => Ok((vec![at_offset(time, offset, zone)?], None)),
        AmbiguousOffset::Fold { before, after } => {
            let first = at_offset(time, before, zone)?;
            let second = at_offset(time, after, zone)?;
            Ok((vec![first, second], Some(Note::HappensTwice)))
        }
        AmbiguousOffset::Gap { before, after } => {
            let gap = Gap::around(time, before, after, zone)?;
            Err(gap.error(zone))
        }
    }
}

/// The first moment of a day is midnight, unless the clocks skip midnight.
fn first_moment(date: Date, zone: &TimeZone) -> Result<Answer, TimestampError> {
    let midnight = date.to_datetime(Time::midnight());
    let (moment, note) = match zone.to_ambiguous_timestamp(midnight).offset() {
        AmbiguousOffset::Unambiguous { offset } | AmbiguousOffset::Fold { before: offset, .. } => {
            (at_offset(midnight, offset, zone)?, None)
        }
        AmbiguousOffset::Gap { before, after } => {
            let gap = Gap::around(midnight, before, after, zone)?;
            // Samoa had no 2011-12-30 at all.
            if gap.to.date() != date {
                return Err(gap.error(zone));
            }
            let note = Note::ClocksWentForward { first: gap.to };
            (Moment::new(gap.transition, zone), Some(note))
        }
    };
    Ok(Answer::FromDate {
        moments: vec![moment],
        note,
    })
}

/// Local times that a clock change skips.
struct Gap {
    transition: Timestamp,
    from: DateTime,
    to: DateTime,
}

impl Gap {
    fn around(
        time: DateTime,
        before: Offset,
        after: Offset,
        zone: &TimeZone,
    ) -> Result<Self, TimestampError> {
        // Read with the later offset, a skipped time falls just before the change.
        let earlier = after
            .to_timestamp(time)
            .map_err(|_| TimestampError::DateOutOfRange)?;
        let transition = zone
            .following(earlier)
            .find(|transition| transition.offset() == after)
            .ok_or(TimestampError::DateOutOfRange)?
            .timestamp();
        Ok(Self {
            transition,
            from: before.to_datetime(transition),
            to: after.to_datetime(transition),
        })
    }

    fn error(&self, zone: &TimeZone) -> TimestampError {
        TimestampError::Skipped {
            zone: zone.iana_name().unwrap_or("this time zone").to_owned(),
            from: self.from,
            to: self.to,
        }
    }
}

/// For a date such as `03/04/2026`, the ways to read it, month first. `None` for
/// any other form.
fn choices(input: &str) -> Result<Option<Vec<String>>, TimestampError> {
    let end = input.find(['T', 't', ' ']).unwrap_or(input.len());
    let (date, rest) = input.split_at(end);
    let parts = ['/', '.', '-'].into_iter().find_map(|separator| {
        let mut parts = date.split(separator);
        let found = [parts.next()?, parts.next()?, parts.next()?];
        parts.next().is_none().then_some(found)
    });
    let Some([first, second, year]) = parts else {
        return Ok(None);
    };
    let digits = |text: &str, lengths: &[usize]| {
        lengths.contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
    };
    if !digits(first, &[1, 2]) || !digits(second, &[1, 2]) || !digits(year, &[4]) {
        return Ok(None);
    }
    let mut choices = Vec::new();
    for (month, day) in [(first, second), (second, first)] {
        let choice = format!("{year}-{month:0>2}-{day:0>2}{rest}");
        match read_date(&choice) {
            // The zeros that were added can make it too long to be converted.
            Ok(_) if is_too_long(&choice) => return Err(TimestampError::TooLong),
            Ok(_) if choices.contains(&choice) => {}
            Ok(_) => choices.push(choice),
            Err(TimestampError::NoSuchDate) => {}
            Err(error) => return Err(error),
        }
    }
    if choices.is_empty() {
        return Err(TimestampError::NoSuchDate);
    }
    Ok(Some(choices))
}

/// The part of a date after the day.
struct Clock {
    time: Time,
    leap_second: bool,
    /// `None` means local time.
    offset: Option<Offset>,
}

/// Reads `YYYY-MM-DD`, RFC 3339, a local date and time, and what [`Moment`] shows.
fn read_date(text: &str) -> Result<(Date, Option<Clock>), TimestampError> {
    let (date, clock) = match text.split_once(['T', 't', ' ']) {
        Some((date, clock)) => (date, Some(clock)),
        None => (text, None),
    };
    let (sign, date) = match date.strip_prefix('-') {
        Some(date) => (-1, date),
        None => (1, date),
    };
    let [year, month, day] = date.split('-').collect::<Vec<_>>()[..] else {
        return Err(TimestampError::NotUnderstood);
    };
    let year = sign * read_digits::<i32>(year, 4..=6)?;
    let month = read_digits(month, 2..=2)?;
    let day = read_digits(day, 2..=2)?;
    let year = i16::try_from(year)
        .ok()
        .filter(|year| (-9999..=9999).contains(year))
        .ok_or(TimestampError::DateOutOfRange)?;
    let date = Date::new(year, month, day).map_err(|_| TimestampError::NoSuchDate)?;
    Ok((date, clock.map(read_clock).transpose()?))
}

fn read_clock(text: &str) -> Result<Clock, TimestampError> {
    let text = text.trim_start();
    let (time, offset) = if let Some(time) = text.strip_suffix("UTC") {
        (time, Some("Z"))
    } else if let Some((time, offset)) = text.split_once("(UTC") {
        let offset = offset.strip_suffix(')');
        (time, Some(offset.ok_or(TimestampError::NotUnderstood)?))
    } else if let Some(at) = text.find(['Z', 'z', '+', '-']) {
        (&text[..at], Some(&text[at..]))
    } else {
        (text, None)
    };
    let (time, leap_second) = read_time(time.trim_end())?;
    Ok(Clock {
        time,
        leap_second,
        offset: offset.map(read_offset).transpose()?,
    })
}

/// Reads `HH:MM`, `HH:MM:SS` and `HH:MM:SS.fraction`, and says if the second is 60.
fn read_time(text: &str) -> Result<(Time, bool), TimestampError> {
    let (hour, minute, second) = match text.split(':').collect::<Vec<_>>()[..] {
        [hour, minute] => (hour, minute, "00"),
        [hour, minute, second] => (hour, minute, second),
        _ => return Err(TimestampError::NotUnderstood),
    };
    let (second, fraction) = second.split_once('.').unwrap_or((second, "0"));
    let hour = read_digits(hour, 2..=2)?;
    let minute = read_digits(minute, 2..=2)?;
    let second = read_digits(second, 2..=2)?;
    let leap_second = second == 60;
    let second = if leap_second { 59 } else { second };
    let time = Time::new(hour, minute, second, read_fraction(fraction)?)
        .map_err(|_| TimestampError::NoSuchTime)?;
    Ok((time, leap_second))
}

/// Reads the digits after the point as nanoseconds.
fn read_fraction(text: &str) -> Result<i32, TimestampError> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(TimestampError::NotUnderstood);
    }
    let digits = text.get(..9).unwrap_or(text);
    read_digits(&format!("{digits:0<9}"), 9..=9)
}

/// Reads `Z`, `+HH:MM` and `-HH:MM`, also with seconds.
fn read_offset(text: &str) -> Result<Offset, TimestampError> {
    if matches!(text, "Z" | "z") {
        return Ok(Offset::UTC);
    }
    let (sign, text) = match text.strip_prefix('-') {
        Some(text) => (-1, text),
        None => (1, text.strip_prefix('+').unwrap_or_default()),
    };
    let (time, leap_second) = read_time(text)?;
    if leap_second || time.subsec_nanosecond() != 0 {
        return Err(TimestampError::NotUnderstood);
    }
    let seconds =
        i32::from(time.hour()) * 3600 + i32::from(time.minute()) * 60 + i32::from(time.second());
    Offset::from_seconds(sign * seconds).map_err(|_| TimestampError::NotUnderstood)
}

fn read_digits<T: FromStr>(
    text: &str,
    lengths: RangeInclusive<usize>,
) -> Result<T, TimestampError> {
    if !lengths.contains(&text.len()) || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(TimestampError::NotUnderstood);
    }
    text.parse().map_err(|_| TimestampError::NotUnderstood)
}

/// A decimal number of any length: the digits, times ten to the power of `power`.
pub(super) struct Decimal {
    pub(super) negative: bool,
    /// From 0 to 9 each, with no zeros at the start. Empty means zero.
    digits: Vec<u8>,
    power: i64,
}

impl Decimal {
    /// Reads digits with an optional sign, fraction and exponent. This covers
    /// every number that JSON allows.
    pub(super) fn read(text: &str) -> Option<Self> {
        let (negative, text) = match text.strip_prefix('-') {
            Some(text) => (true, text),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (number, exponent) = match text.split_once(['e', 'E']) {
            Some((number, exponent)) => (number, read_exponent(exponent)?),
            None => (text, 0),
        };
        let (whole, fraction) = match number.split_once('.') {
            Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
            Some(_) => return None,
            None => (number, ""),
        };
        let digits: Vec<u8> = whole.bytes().chain(fraction.bytes()).collect();
        if whole.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(Self {
            negative,
            digits: digits
                .into_iter()
                .skip_while(|&digit| digit == b'0')
                .map(|digit| digit - b'0')
                .collect(),
            power: exponent.saturating_sub_unsigned(fraction.len() as u64),
        })
    }

    /// How many digits stand before the point, without zeros at the start.
    pub(super) fn whole_digits(&self) -> i64 {
        if self.digits.is_empty() {
            return 0;
        }
        self.power.saturating_add_unsigned(self.digits.len() as u64)
    }

    /// Reads the number as time since 1970. `None` if it is outside the years that
    /// can be shown. Anything smaller than a nanosecond is dropped.
    pub(super) fn timestamp(&self, unit: Unit) -> Option<Timestamp> {
        // The longest result in range has 21 digits, and 30 always fit in an i128.
        let kept = self.whole_digits().saturating_add(unit.power().into());
        let kept = usize::try_from(kept.max(0))
            .ok()
            .filter(|&kept| kept <= 30)?;
        let digits = self.digits.iter().copied().chain(iter::repeat(0));
        let nanoseconds = digits
            .take(kept)
            .fold(0_i128, |sum, digit| sum * 10 + i128::from(digit));
        let sign = if self.negative { -1 } else { 1 };
        Timestamp::from_nanosecond(sign * nanoseconds).ok()
    }
}

fn read_exponent(text: &str) -> Option<i64> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // Only digits are left, so the one way to fail is a number too big for i64.
    let exponent = digits.parse().unwrap_or(i64::MAX);
    Some(if negative { -exponent } else { exponent })
}

#[cfg(test)]
mod tests;
