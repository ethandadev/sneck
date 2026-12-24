//! Action 19: Explain a cron schedule.
//!
//! The rules follow the published source of cronie and of the cron in macOS.
//! Where the two differ, a note says so.

use std::fmt;

use jiff::civil::{Date, DateTime};
use jiff::tz::AmbiguousOffset;
use jiff::{Timestamp, ToSpan, ZonedDateTime};

use super::a022_convert_number_bases::{is_hidden, with_codes};

const RUNS: usize = 5;

/// The same weekday on 29 February comes back within 40 years, so a schedule
/// without a run in this time never runs.
const YEARS: i64 = 50;

/// Of one part, in bytes. A list of all 60 minutes has 169.
const LONGEST_PART: usize = 500;

/// How many times of day are listed before they are summed up.
const LISTED_TIMES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExplanation {
    /// The time zone of the runs, such as `Europe/London`.
    pub zone: String,
    /// Whatever follows the schedule.
    pub command: Option<String>,
    /// What macOS cron and cronie do.
    pub reading: Reading,
    /// What programs do that need only one of the two day parts to match. Set
    /// only if that is different.
    pub other_reading: Option<Reading>,
    pub notes: Vec<CronNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// Such as `Runs at 09:00 every Monday`.
    pub text: String,
    pub runs: Runs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runs {
    /// The next five, or fewer if there are not that many in 50 years.
    Next(Vec<Run>),
    Never,
    /// When cron starts, so there is no time to show.
    AtStart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The time on the clock that the schedule asks for.
    pub local: DateTime,
    /// The moment of the run. If the clock skips `local`, the first moment after
    /// that.
    pub at: ZonedDateTime,
    pub clock_change: Option<ClockChange>,
}

/// Why a run is special. Its text is for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockChange {
    /// The clock jumps over the time.
    Skipped,
    /// The time comes twice, and cron programs treat it differently.
    Repeated,
    /// The time comes twice, and each is a run in every cron program.
    BothTimes,
}

/// Something to know about a schedule. Its text is for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CronNote {
    /// The two day parts are combined in two ways, see `other_reading`.
    TwoReadings,
    /// `5/15`, which only some programs accept.
    StepWithoutRange {
        part: Part,
        written: String,
        better: String,
    },
    /// `fri-sun`, which only some programs understand.
    EndsOnSunday { written: String, better: String },
    /// There are fewer than five runs in the time that is searched.
    FewRuns,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CronError {
    #[error("Type a cron schedule, such as 30 4 * * 1")]
    Empty,
    #[error("This has several lines. Choose one schedule")]
    SeveralLines,
    #[error("Cron skips lines that start with #. Leave out the # to explain this one")]
    Comment,
    #[error("A cron schedule has five parts, such as 30 4 * * 1. This one has {found}")]
    TooFewParts { found: usize },
    #[error(
        "This schedule has six parts, but cron has five. If the first is for seconds or the last for years, leave it out"
    )]
    SixParts,
    #[error(
        "{name} is not known. Use @hourly, @daily, @midnight, @weekly, @monthly, @yearly, @annually or @reboot"
    )]
    UnknownShortcut { name: String },
    #[error("{}", refusal(*.symbol))]
    Unsupported { symbol: char },
    #[error("The part for the {part} is too long. List each value only once")]
    TooLong { part: Part },
    #[error("{text} in the part for the {part} cannot be read. Use forms such as {}", .part.examples())]
    Unreadable { text: String, part: Part },
    #[error("{name} is a name for another part, not for the {part}")]
    NameInWrongPart { name: String, part: Part },
    #[error("{value} does not fit the {part}, which goes from {} to {}", .part.lowest(), .part.highest())]
    OutOfRange { value: String, part: Part },
    #[error("{range} in the part for the {part} runs backward. List the values one by one instead")]
    Backward { range: String, part: Part },
    #[error("The step after / in the part for the {part} has to be 1 or more")]
    ZeroStep { part: Part },
    #[error("This date is too far in the future to look for runs")]
    TooLate,
}

/// The five parts of a schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Minute,
    Hour,
    DayOfMonth,
    Month,
    Weekday,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

impl Part {
    fn lowest(self) -> u8 {
        match self {
            Self::Minute | Self::Hour | Self::Weekday => 0,
            Self::DayOfMonth | Self::Month => 1,
        }
    }

    fn highest(self) -> u8 {
        match self {
            Self::Minute => 59,
            Self::Hour => 23,
            Self::DayOfMonth => 31,
            Self::Month => 12,
            Self::Weekday => 7,
        }
    }

    /// How many different values there are. Sunday has two numbers.
    fn how_many(self) -> u32 {
        match self {
            Self::Weekday => 7,
            _ => u32::from(self.highest() - self.lowest()) + 1,
        }
    }

    /// The value of a name with three letters, such as `jan` or `MON`.
    fn named(self, name: &str) -> Option<u8> {
        let names: &[&str] = match self {
            Self::Month => &MONTHS,
            Self::Weekday => &WEEKDAYS,
            _ => &[],
        };
        (self.lowest()..)
            .zip(names)
            .find(|(_, full)| full[..3].eq_ignore_ascii_case(name))
            .map(|(value, _)| value)
    }

    fn examples(self) -> &'static str {
        match self {
            Self::Minute => "0, 0,30, 10-20 or */5",
            Self::Hour => "9, 9,17, 9-17 or */2",
            Self::DayOfMonth => "1, 1,15, 1-7 or */2",
            Self::Month => "1, JAN, 1,7, 6-8 or */3",
            Self::Weekday => "1, MON, 1,5 or MON-FRI",
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Minute => "minute",
            Self::Hour => "hour",
            Self::DayOfMonth => "day of the month",
            Self::Month => "month",
            Self::Weekday => "day of the week",
        })
    }
}

fn refusal(symbol: char) -> &'static str {
    match symbol {
        '?' => "Cron does not know ?. Write * instead",
        '~' => {
            "~ picks a random time in some cron programs, so its runs cannot be listed. Write a number instead"
        }
        '#' => {
            "Cron cannot count weekdays in a month, so # does not work. Write a day range and a weekday check in the command instead"
        }
        'W' => {
            "Cron cannot look for the nearest weekday, so W does not work. Write the days instead"
        }
        _ => "Cron cannot look for the last day, so L does not work. Write the days instead",
    }
}

impl fmt::Display for ClockChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Skipped => {
                "The clocks go forward and skip this time. Cron programs differ: cronie runs it right after the change, and macOS leaves it out unless set otherwise"
            }
            Self::Repeated => {
                "The clocks go back and this time comes twice. Cron programs differ: cronie runs it once, and macOS runs it twice unless set otherwise"
            }
            Self::BothTimes => "The clocks go back and this time comes twice. It runs both times",
        })
    }
}

impl fmt::Display for CronNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TwoReadings => f.write_str(
                "Cron programs differ, because one of the day parts starts with *. macOS and cronie need both day parts to match, and others need only one",
            ),
            Self::StepWithoutRange {
                part,
                written,
                better,
            } => write!(
                f,
                "In the part for the {part}, macOS accepts {written}, but cronie refuses it. {better} means the same in both"
            ),
            Self::EndsOnSunday { written, better } => write!(
                f,
                "cronie accepts {written}, but on macOS it matches no day. {better} means the same in both"
            ),
            Self::FewRuns => {
                write!(f, "There are no other runs in the next {YEARS} years")
            }
        }
    }
}

impl Run {
    /// Such as `Fri 11 Dec 2026`.
    pub fn date_text(&self) -> String {
        self.local.strftime("%a %-d %b %Y").to_string()
    }

    /// Such as `04:30`.
    pub fn time_text(&self) -> String {
        self.local.strftime("%H:%M").to_string()
    }
}

/// Explains one line of a crontab. The runs are those after `now`, in its time
/// zone.
pub fn explain_cron(text: &str, now: &ZonedDateTime) -> Result<CronExplanation, CronError> {
    // A command can end with a hidden character that belongs to an emoji.
    let text = text.trim_start_matches(is_hidden).trim_end();
    if text.is_empty() {
        return Err(CronError::Empty);
    }
    if text.contains(['\n', '\r']) {
        return Err(CronError::SeveralLines);
    }
    if text.starts_with('#') {
        return Err(CronError::Comment);
    }
    let zone = now
        .time_zone()
        .iana_name()
        .map_or_else(|| now.offset().to_string(), str::to_owned);

    let mut rest = text;
    let mut notes = Vec::new();
    let schedule = if text.starts_with('@') {
        let name = next_word(&mut rest).unwrap_or(text);
        match name {
            "@reboot" => None,
            "@hourly" => Some("0 * * * *"),
            "@daily" | "@midnight" => Some("0 0 * * *"),
            "@weekly" => Some("0 0 * * 0"),
            "@monthly" => Some("0 0 1 * *"),
            "@yearly" | "@annually" => Some("0 0 1 1 *"),
            _ => {
                return Err(CronError::UnknownShortcut {
                    name: shorten(name),
                });
            }
        }
        .map(|mut parts| Schedule::read(&mut parts, &mut notes))
        .transpose()?
    } else {
        Some(Schedule::read(&mut rest, &mut notes)?)
    };
    let command = Some(rest.trim())
        .filter(|command| !command.is_empty())
        .map(str::to_owned);

    let Some(schedule) = schedule else {
        return Ok(CronExplanation {
            zone,
            command,
            reading: Reading {
                text: "Runs once each time cron starts, which is usually when the computer starts"
                    .to_owned(),
                runs: Runs::AtStart,
            },
            other_reading: None,
            notes,
        });
    };
    let (day, weekday) = (schedule.day, schedule.weekday);
    let both = day.starts_with_star || weekday.starts_with_star;
    let reading = schedule.reading(both, now)?;
    // Other programs look for a whole `*` and not only for its character.
    let differs = both && !day.is_star && !weekday.is_star && !(day.full && weekday.full);
    let other_reading = differs.then(|| schedule.reading(false, now)).transpose()?;
    if differs {
        notes.push(CronNote::TwoReadings);
    }
    if matches!(&reading.runs, Runs::Next(runs) if runs.len() < RUNS) {
        notes.push(CronNote::FewRuns);
    }
    Ok(CronExplanation {
        zone,
        command,
        reading,
        other_reading,
        notes,
    })
}

/// Which values one part allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Allowed {
    /// Bit 5 stands for the value 5. Sunday is only bit 0.
    bits: u64,
    /// Both cronie and macOS look only at the first character.
    starts_with_star: bool,
    /// The first item is a `*` without a step.
    is_star: bool,
    /// Every value is allowed.
    full: bool,
}

impl Allowed {
    fn has(self, value: i8) -> bool {
        u32::try_from(value).is_ok_and(|value| self.bits >> value & 1 == 1)
    }

    fn values(self) -> Vec<u8> {
        (0..64)
            .filter(|value| self.bits >> value & 1 == 1)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Schedule {
    minute: Allowed,
    hour: Allowed,
    day: Allowed,
    month: Allowed,
    weekday: Allowed,
}

impl Schedule {
    /// Takes five parts from the start of `rest`.
    fn read(rest: &mut &str, notes: &mut Vec<CronNote>) -> Result<Self, CronError> {
        let mut words = [""; 5];
        for (found, word) in words.iter_mut().enumerate() {
            *word = next_word(rest).ok_or(CronError::TooFewParts { found })?;
        }
        if next_word(&mut { *rest }).is_some_and(looks_like_a_part) {
            return Err(CronError::SixParts);
        }
        let [minute, hour, day, month, weekday] = words;
        Ok(Self {
            minute: read_part(minute, Part::Minute, notes)?,
            hour: read_part(hour, Part::Hour, notes)?,
            day: read_part(day, Part::DayOfMonth, notes)?,
            month: read_part(month, Part::Month, notes)?,
            weekday: read_part(weekday, Part::Weekday, notes)?,
        })
    }

    /// `both` says whether both day parts have to match, or only one of them.
    fn reading(&self, both: bool, now: &ZonedDateTime) -> Result<Reading, CronError> {
        let runs = self.next_runs(both, now)?;
        let text = self.text(both);
        Ok(if runs.is_empty() {
            Reading {
                text: format!("Never runs. No date in the next {YEARS} years fits \"{text}\""),
                runs: Runs::Never,
            }
        } else {
            Reading {
                text: format!("Runs {text}"),
                runs: Runs::Next(runs),
            }
        })
    }

    fn matches(&self, date: Date, both: bool) -> bool {
        let day = self.day.has(date.day());
        let weekday = self.weekday.has(date.weekday().to_sunday_zero_offset());
        self.month.has(date.month()) && if both { day && weekday } else { day || weekday }
    }

    fn next_runs(&self, both: bool, now: &ZonedDateTime) -> Result<Vec<Run>, CronError> {
        let last = now
            .date()
            .checked_add(YEARS.years())
            .map_err(|_| CronError::TooLate)?;
        // Where clocks go back past midnight, a time of yesterday can still come.
        let mut date = now.date().yesterday().unwrap_or(now.date());
        let mut runs = Vec::new();
        loop {
            // For the same reason, the day after the fifth run is looked at too.
            let enough = runs.len() >= RUNS;
            if self.matches(date, both) {
                self.add_runs(date, now, &mut runs);
            }
            if enough || date >= last {
                break;
            }
            date = date.tomorrow().map_err(|_| CronError::TooLate)?;
        }
        runs.sort_by_key(|run| (run.at.timestamp(), run.local));
        runs.truncate(RUNS);
        Ok(runs)
    }

    /// Adds the runs of one day that are after `now`.
    fn add_runs(&self, date: Date, now: &ZonedDateTime, runs: &mut Vec<Run>) {
        let zone = now.time_zone();
        // Cronie calls these wildcard jobs. They follow the clock on the wall,
        // while other jobs are run once on days when the clock changes.
        let follows_clock = self.minute.starts_with_star || self.hour.starts_with_star;
        let times = (0..24)
            .filter(|hour| self.hour.has(*hour))
            .flat_map(|hour| (0..60).map(move |minute| (hour, minute)))
            .filter(|(_, minute)| self.minute.has(*minute));
        for (hour, minute) in times {
            let local = date.at(hour, minute, 0, 0);
            let found = zone.to_ambiguous_timestamp(local);
            let mut add = |at: Timestamp, clock_change| {
                if at > now.timestamp() {
                    runs.push(Run {
                        local,
                        at: at.to_zoned_datetime(zone.clone()),
                        clock_change,
                    });
                    return true;
                }
                false
            };
            match found.offset() {
                AmbiguousOffset::Unambiguous { .. } => {
                    if let Ok(at) = found.compatible() {
                        add(at, None);
                    }
                }
                AmbiguousOffset::Gap { .. } if follows_clock => {}
                AmbiguousOffset::Gap { .. } => {
                    // This moment is after the change or exactly on it, and the
                    // search leaves out a change exactly on its start.
                    let Ok(after) = found.later() else { continue };
                    let start = after.checked_add(1.second()).unwrap_or(after);
                    let change = zone.preceding(start).next();
                    let at = change.map_or(after, |change| change.timestamp());
                    add(at, Some(ClockChange::Skipped));
                }
                AmbiguousOffset::Fold { .. } => {
                    let (Ok(first), Ok(second)) = (found.earlier(), found.later()) else {
                        continue;
                    };
                    if follows_clock {
                        add(first, Some(ClockChange::BothTimes));
                        add(second, Some(ClockChange::BothTimes));
                    } else if !add(first, Some(ClockChange::Repeated)) {
                        add(second, Some(ClockChange::Repeated));
                    }
                }
            }
        }
    }

    /// Such as `at 04:30 on day 1 and 15 of the month, and also every Friday`.
    fn text(&self, both: bool) -> String {
        let time = TimeText::new(&self.minute.values(), &self.hour.values());
        let months = month_names(&self.month.values());
        let day = month_day_text(&self.day.values(), months.as_deref());
        let weekdays = self.weekday.values();
        let in_months = months.map_or_else(String::new, |months| format!(" in {months}"));
        // A part with every value decides nothing if the other one has to match.
        let days = match (both && self.day.full, both && self.weekday.full) {
            (true, true) if time.all_day => return format!("{}{in_months}", time.text),
            (true, true) => format!("every day{in_months}"),
            (true, false) => format!("{}{in_months}", every_weekday(&weekdays)),
            (false, true) => day,
            (false, false) if both => {
                format!("{day}, but only if it is {}", a_weekday(&weekdays))
            }
            (false, false) => {
                format!("{day}, and also {}{in_months}", every_weekday(&weekdays))
            }
        };
        let comma = if !time.is_list && days.starts_with("every") {
            ","
        } else {
            ""
        };
        format!("{}{comma} {days}", time.text)
    }
}

/// Takes the next word and the space before it.
fn next_word<'a>(rest: &mut &'a str) -> Option<&'a str> {
    let text = rest.trim_start();
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    let (word, after) = text.split_at(end);
    *rest = after;
    (!word.is_empty()).then_some(word)
}

/// Whether a sixth word is a part of a schedule and not a command. Capital L and
/// W count as symbols, but `w` is a command, and # starts a comment of the shell.
fn looks_like_a_part(word: &str) -> bool {
    let mut names =
        word.split(|character: char| character.is_ascii_digit() || "*,-/?#~".contains(character));
    !word.starts_with('#')
        && names.all(|name| {
            matches!(name, "" | "L" | "W" | "LW")
                || Part::Month.named(name).is_some()
                || Part::Weekday.named(name).is_some()
        })
}

fn read_part(word: &str, part: Part, notes: &mut Vec<CronNote>) -> Result<Allowed, CronError> {
    if word.len() > LONGEST_PART {
        return Err(CronError::TooLong { part });
    }
    let mut add_note = |note| {
        if !notes.contains(&note) {
            notes.push(note);
        }
    };
    if let Some(symbol) = word.chars().find(|character| "?#~".contains(*character)) {
        return Err(CronError::Unsupported { symbol });
    }
    let mut bits = 0_u64;
    for item in word.split(',') {
        let unreadable = || CronError::Unreadable {
            text: shorten(if item.is_empty() { word } else { item }),
            part,
        };
        let (range, step) = match item.split_once('/') {
            Some((range, step)) => (range, Some(read_number(step).ok_or_else(unreadable)?)),
            None => (item, None),
        };
        if step == Some(0) {
            return Err(CronError::ZeroStep { part });
        }
        let (start, end) = if range == "*" {
            (part.lowest(), part.highest())
        } else if let Some((start, end)) = range.split_once('-') {
            let start = read_value(start, part).ok_or_else(unreadable)??;
            let end = read_value(end, part).ok_or_else(unreadable)??;
            if part == Part::Weekday && end == 0 && start > 0 {
                add_note(CronNote::EndsOnSunday {
                    written: shorten(range),
                    better: format!("{start}-7"),
                });
                (start, 7)
            } else {
                (start, end)
            }
        } else {
            let start = read_value(range, part).ok_or_else(unreadable)??;
            if let Some(step) = step {
                add_note(CronNote::StepWithoutRange {
                    part,
                    written: shorten(item),
                    better: format!("{start}-{}/{step}", part.highest()),
                });
                (start, part.highest())
            } else {
                (start, start)
            }
        };
        if start > end {
            return Err(CronError::Backward {
                range: shorten(range),
                part,
            });
        }
        let step = step.map_or(1, |step| usize::try_from(step).unwrap_or(usize::MAX));
        for value in (start..=end).step_by(step) {
            // 0 and 7 both mean Sunday.
            let value = if part == Part::Weekday {
                value % 7
            } else {
                value
            };
            bits |= 1 << value;
        }
    }
    Ok(Allowed {
        bits,
        starts_with_star: word.starts_with('*'),
        is_star: word.split(',').next() == Some("*"),
        full: bits.count_ones() == part.how_many(),
    })
}

/// A number or a name. `None` if it is neither.
fn read_value(text: &str, part: Part) -> Option<Result<u8, CronError>> {
    if let Some(value) = part.named(text) {
        return Some(Ok(value));
    }
    if Part::Month.named(text).is_some() || Part::Weekday.named(text).is_some() {
        return Some(Err(CronError::NameInWrongPart {
            name: text.to_owned(),
            part,
        }));
    }
    // Forms of other schedulers, such as L, 5L, 15W and LW.
    let letters = text.trim_start_matches(|digit: char| digit.is_ascii_digit());
    if matches!(letters, "L" | "l" | "W" | "w" | "LW" | "lw") {
        let symbol = if letters.eq_ignore_ascii_case("w") {
            'W'
        } else {
            'L'
        };
        return Some(Err(CronError::Unsupported { symbol }));
    }
    let value = read_number(text)?;
    let fits = |value: &u8| (part.lowest()..=part.highest()).contains(value);
    Some(
        u8::try_from(value)
            .ok()
            .filter(fits)
            .ok_or_else(|| CronError::OutOfRange {
                value: shorten(text),
                part,
            }),
    )
}

/// Reads digits only, without a sign. A number too large for the type becomes
/// the largest one, which is out of range for every part.
fn read_number(text: &str) -> Option<u32> {
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().unwrap_or(u32::MAX))
}

/// Keeps a message readable whatever was typed.
fn shorten(text: &str) -> String {
    match text.char_indices().nth(20) {
        Some((end, _)) => format!("{}...", with_codes(&text[..end])),
        None => with_codes(text),
    }
}

/// The times of day in words.
struct TimeText {
    text: String,
    /// The text names each time, such as `at 09:00 and 17:00`.
    is_list: bool,
    /// There is a run in every hour, and the text says so.
    all_day: bool,
}

impl TimeText {
    fn new(minutes: &[u8], hours: &[u8]) -> Self {
        let clock = |hour: u8, minute: u8| format!("{hour:02}:{minute:02}");
        let first = clock(hours[0], minutes[0]);
        let last = clock(hours[hours.len() - 1], minutes[minutes.len() - 1]);
        let all_day = hours.len() == 24;
        let hour_step = step(hours);

        if minutes.len() * hours.len() <= LISTED_TIMES {
            let times = hours
                .iter()
                .flat_map(|hour| minutes.iter().map(|minute| clock(*hour, *minute)))
                .collect();
            return Self {
                text: format!("at {}", join(times)),
                is_list: true,
                all_day: false,
            };
        }
        if let ([_], false, Some(step)) = (minutes, all_day, hour_step) {
            return Self {
                text: format!("{} from {first} to {last}", every(step, "hour")),
                is_list: false,
                all_day: false,
            };
        }

        // Whether the minutes are numbers, which then need an hour after them.
        let (minute_text, numbered) = match step(minutes) {
            Some(step) if minutes[0] == 0 && minutes.len() * usize::from(step) == 60 => {
                (every(step, "minute"), false)
            }
            Some(step) if step > 1 && minutes.len() > LISTED_TIMES => (
                format!(
                    "every {step} minutes from minute {} to {}",
                    minutes[0],
                    minutes[minutes.len() - 1]
                ),
                true,
            ),
            _ => (format!("at minute {}", numbers(minutes)), true),
        };
        let hour_text = match (all_day, hours.len() == 1 || hour_step == Some(1)) {
            (true, _) if numbered => " of every hour".to_owned(),
            (true, _) => String::new(),
            (false, true) if numbered => format!(" of each hour from {first} to {last}"),
            (false, true) => format!(" from {first} to {last}"),
            (false, false) => {
                let link = if numbered { "of" } else { "in" };
                format!(" {link} hour {}", numbers(hours))
            }
        };
        Self {
            text: format!("{minute_text}{hour_text}"),
            is_list: false,
            all_day,
        }
    }
}

fn every(step: u8, unit: &str) -> String {
    if step == 1 {
        format!("every {unit}")
    } else {
        format!("every {step} {unit}s")
    }
}

/// `months` is `None` if every month is meant.
fn month_day_text(days: &[u8], months: Option<&str>) -> String {
    let months = months.unwrap_or("the month");
    match step(days) {
        Some(step) if step > 1 && days.len() > LISTED_TIMES => format!(
            "on day {} to {} of {months} in steps of {step}",
            days[0],
            days[days.len() - 1]
        ),
        _ => format!("on day {} of {months}", numbers(days)),
    }
}

fn every_weekday(days: &[u8]) -> String {
    if days.len() == 7 {
        return "every day".to_owned();
    }
    match weekday_run(days) {
        Some((first, last)) => format!("every day from {first} to {last}"),
        None => format!("every {}", join(weekday_names(days))),
    }
}

fn a_weekday(days: &[u8]) -> String {
    let names = weekday_names(days);
    match names.split_last() {
        Some((last, [])) => format!("a {last}"),
        Some((last, others)) => format!("a {} or {last}", others.join(", ")),
        None => String::new(),
    }
}

/// From Monday to Sunday.
fn weekday_names(days: &[u8]) -> Vec<String> {
    let mut days = days.to_vec();
    days.sort_by_key(|day| (day + 6) % 7);
    days.iter()
        .map(|day| WEEKDAYS[usize::from(day % 7)].to_owned())
        .collect()
}

/// The first and last day if there are three or more in a row, also across the
/// end of the week.
fn weekday_run(days: &[u8]) -> Option<(&'static str, &'static str)> {
    let length = u8::try_from(days.len())
        .ok()
        .filter(|length| *length >= 3)?;
    let first = days
        .iter()
        .find(|first| (0..length).all(|next| days.contains(&((*first + next) % 7))))?;
    let last = (first + length - 1) % 7;
    Some((WEEKDAYS[usize::from(*first)], WEEKDAYS[usize::from(last)]))
}

/// `None` if every month is meant.
fn month_names(months: &[u8]) -> Option<String> {
    let name = |month: u8| MONTHS[usize::from(month - 1)].to_owned();
    (months.len() < MONTHS.len()).then(|| join(ranges(months, name)))
}

fn numbers(values: &[u8]) -> String {
    join(ranges(values, |value| value.to_string()))
}

/// Writes three or more values in a row as a range, such as `1 to 5`.
fn ranges(values: &[u8], name: impl Fn(u8) -> String) -> Vec<String> {
    let mut texts = Vec::new();
    for run in values.chunk_by(|a, b| a + 1 == *b) {
        match run {
            [first, _, .., last] => texts.push(format!("{} to {}", name(*first), name(*last))),
            _ => texts.extend(run.iter().map(|value| name(*value))),
        }
    }
    texts
}

/// `a, b and c`.
fn join(mut texts: Vec<String>) -> String {
    let last = texts.pop().unwrap_or_default();
    if texts.is_empty() {
        last
    } else {
        format!("{} and {last}", texts.join(", "))
    }
}

/// The distance between the values if it is always the same.
fn step(values: &[u8]) -> Option<u8> {
    let mut steps = values.windows(2).map(|pair| pair[1] - pair[0]);
    let first = steps.next()?;
    steps.all(|step| step == first).then_some(first)
}

#[cfg(test)]
mod tests;
