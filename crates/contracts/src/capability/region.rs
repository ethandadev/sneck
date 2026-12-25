use super::{Answer, unsupported};

/// How the person writes numbers, dates, money and measures, as the system has
/// it. What they changed there by hand counts, and not only what is usual in the
/// region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionDetails {
    /// A BCP 47 language tag, such as `en-US`. If the person sorts in another
    /// order than the usual one, the tag says so, as in `de-DE-u-co-phonebk`.
    pub locale: String,
    /// An ISO 4217 code with three capital letters, such as `EUR`. Nothing if
    /// the system names no such code.
    pub currency: Option<String>,
    pub first_weekday: Weekday,
    /// Between the whole number and the rest, mostly a point or a comma.
    pub decimal_mark: char,
    /// Between the groups of a long number, such as a comma, a point or a narrow
    /// space. Nothing if long numbers have no groups.
    pub grouping_mark: Option<char>,
    /// What `03/04/2027` means.
    pub date_order: DateOrder,
    /// `15:30` and not `3:30 PM`. The same as `Look::clock_24`.
    pub clock_24: bool,
    /// Nothing if the system does not say in which unit temperatures are shown.
    pub fahrenheit: Option<bool>,
    pub measures: Measures,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DateOrder {
    DayMonthYear,
    MonthDayYear,
    YearMonthDay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Measures {
    Metric,
    /// Miles, pounds and US gallons.
    Us,
    /// Mostly metric, with miles, and with UK gallons and pints.
    Uk,
}

pub trait Region: Send + Sync {
    /// The person can change these while Sneck runs, so ask again each time and
    /// keep none of them.
    fn details(&self) -> Answer<RegionDetails> {
        unsupported()
    }
}
