use proptest::prelude::*;

use super::*;

const NEW_YORK: &str = "America/New_York";

/// The unit label and the times for a number, or the times and the note for a date.
fn answer(input: &str, unit: Option<Unit>, zone: &str) -> Vec<String> {
    match convert(input, unit, zone) {
        Ok(Answer::FromNumber { unit, moment }) => vec![unit.label(), moment.local(), moment.utc()],
        Ok(Answer::FromDate { moments, note }) => moments
            .iter()
            .flat_map(|moment| [moment.local(), moment.timestamp(Unit::Seconds)])
            .chain(note.map(|note| note.to_string()))
            .collect(),
        Ok(Answer::Ask { choices }) => choices,
        Err(error) => vec![error.to_string()],
    }
}

fn only_moment(input: &str, unit: Option<Unit>, zone: &str) -> Moment {
    match convert(input, unit, zone) {
        Ok(Answer::FromNumber { moment, .. }) => moment,
        Ok(Answer::FromDate { moments, .. }) if moments.len() == 1 => moments[0],
        other => panic!("{input:?} in {zone} gave {other:?}"),
    }
}

fn error(input: &str, zone: &str) -> TimestampError {
    convert(input, None, zone).unwrap_err()
}

/// The exact test of the specification.
#[test]
fn converts_the_examples_of_the_specification() {
    assert_eq!(
        answer("1798034400", None, NEW_YORK),
        [
            "Read as seconds",
            "2026-12-23 09:00:00 (UTC-05:00)",
            "2026-12-23 14:00:00 UTC"
        ]
    );
    assert_eq!(
        answer("1798034400000", None, NEW_YORK),
        [
            "Read as milliseconds",
            "2026-12-23 09:00:00 (UTC-05:00)",
            "2026-12-23 14:00:00 UTC"
        ]
    );

    let back = only_moment("2026-12-23 09:00:00", None, NEW_YORK);
    assert_eq!(back.timestamp(Unit::Seconds), "1798034400");
    assert_eq!(back.timestamp(Unit::Milliseconds), "1798034400000");

    assert_eq!(
        answer("2026-10-25 01:30", None, "Europe/London"),
        [
            "2026-10-25 01:30:00 (UTC+01:00)",
            "1792888200",
            "2026-10-25 01:30:00 (UTC+00:00)",
            "1792891800",
            "This time happens twice, because the clocks went back."
        ]
    );
    assert_eq!(
        answer("2026-04-24", None, "Africa/Cairo"),
        [
            "2026-04-24 01:00:00 (UTC+03:00)",
            "1776981600",
            "The clocks went forward, so this day starts at 01:00:00."
        ]
    );
}

#[test]
fn the_size_decides_the_unit_and_a_switch_overrides_it() {
    for (input, unit) in [
        ("0", Unit::Seconds),
        ("-1", Unit::Seconds),
        ("99999999999", Unit::Seconds),
        ("99999999999.9", Unit::Seconds),
        ("-99999999999", Unit::Seconds),
        ("0000000000001", Unit::Seconds),
        ("100000000000", Unit::Milliseconds),
        ("-100000000000", Unit::Milliseconds),
    ] {
        match convert(input, None, "UTC") {
            Ok(Answer::FromNumber { unit: read, .. }) => assert_eq!(read, unit, "{input}"),
            other => panic!("{input}: {other:?}"),
        }
    }
    // The two ends of what is misread, from the specification.
    let utc = |input, unit| only_moment(input, Some(unit), "UTC").utc();
    assert_eq!(
        utc("-99999999999", Unit::Milliseconds),
        "1966-10-31 14:13:20.001 UTC"
    );
    assert_eq!(
        utc("99999999999", Unit::Milliseconds),
        "1973-03-03 09:46:39.999 UTC"
    );
    for (input, unit) in [
        ("1798034400", Unit::Seconds),
        ("1798034400000", Unit::Milliseconds),
        ("1798034400000000", Unit::Microseconds),
        ("1798034400000000000", Unit::Nanoseconds),
    ] {
        assert_eq!(utc(input, unit), "2026-12-23 14:00:00 UTC");
    }
}

#[test]
fn long_numbers_offer_the_unit_that_fits() {
    let suggested = |input: &str, unit| match convert(input, unit, "UTC") {
        Err(TimestampError::NumberOutOfRange { suggested, .. }) => suggested,
        other => panic!("{input}: {other:?}"),
    };
    let micro = Some(Unit::Microseconds);
    let nano = Some(Unit::Nanoseconds);
    assert_eq!(suggested("1798034400000000", None), micro);
    assert_eq!(suggested("-1798034400000000", None), micro);
    assert_eq!(suggested("1798034400000000", Some(Unit::Seconds)), micro);
    assert_eq!(suggested("1798034400000000000", None), nano);
    assert_eq!(suggested("1798034400000000000", micro), nano);
    assert_eq!(suggested("17980344000000000", None), None);
    assert_eq!(suggested(&"9".repeat(MAX_CHARS), None), None);
    assert_eq!(
        answer("1798034400000000", None, "UTC"),
        [
            "Read as milliseconds, this is outside the years -9999 to 9999, \
             or within two days of either end. Try microseconds instead."
        ]
    );
    assert_eq!(
        answer("1798034400000", Some(Unit::Seconds), "UTC"),
        ["Read as seconds, this is outside the years -9999 to 9999, \
             or within two days of either end. Check the number or try another unit."]
    );
}

#[test]
fn zero_negative_and_decimal_numbers_work() {
    for (input, utc, seconds, milliseconds) in [
        ("0", "1970-01-01 00:00:00 UTC", "0", "0"),
        ("-0", "1970-01-01 00:00:00 UTC", "0", "0"),
        ("+60", "1970-01-01 00:01:00 UTC", "60", "60000"),
        ("-1", "1969-12-31 23:59:59 UTC", "-1", "-1000"),
        ("-1.5", "1969-12-31 23:59:58.5 UTC", "-1.5", "-1500"),
        (
            " 1700000000.5\n",
            "2023-11-14 22:13:20.5 UTC",
            "1700000000.5",
            "1700000000500",
        ),
        (
            "1700000000.123456789999",
            "2023-11-14 22:13:20.123456789 UTC",
            "1700000000.123456789",
            "1700000000123.456789",
        ),
        (
            "1700000000123.25",
            "2023-11-14 22:13:20.12325 UTC",
            "1700000000.12325",
            "1700000000123.25",
        ),
    ] {
        let moment = only_moment(input, None, NEW_YORK);
        assert_eq!(moment.utc(), utc, "{input}");
        assert_eq!(moment.timestamp(Unit::Seconds), seconds, "{input}");
        assert_eq!(
            moment.timestamp(Unit::Milliseconds),
            milliseconds,
            "{input}"
        );
    }
}

#[test]
fn shows_the_offset_of_the_date() {
    for (input, zone, local) in [
        ("1782223200", NEW_YORK, "2026-06-23 10:00:00 (UTC-04:00)"),
        ("0", "Asia/Kathmandu", "1970-01-01 05:30:00 (UTC+05:30)"),
        (
            "1798034400",
            "Asia/Kathmandu",
            "2026-12-23 19:45:00 (UTC+05:45)",
        ),
        // Before 1883-11-18 New York kept its own solar time.
        (
            "-3000000000",
            NEW_YORK,
            "1874-12-07 13:43:58 (UTC-04:56:02)",
        ),
    ] {
        assert_eq!(only_moment(input, None, zone).local(), local);
    }
}

/// The clock can move to another zone while the app runs, so nothing is kept.
#[test]
fn uses_the_zone_of_each_call() {
    let local = |zone| only_moment("1798034400", None, zone).local();
    assert_eq!(local(NEW_YORK), "2026-12-23 09:00:00 (UTC-05:00)");
    assert_eq!(local("Asia/Tokyo"), "2026-12-23 23:00:00 (UTC+09:00)");
    assert_eq!(local(NEW_YORK), "2026-12-23 09:00:00 (UTC-05:00)");
}

#[test]
fn reads_rfc_3339() {
    // The first four are the examples of RFC 3339, section 5.8.
    for (input, utc) in [
        ("1985-04-12T23:20:50.52Z", "1985-04-12 23:20:50.52 UTC"),
        ("1996-12-19T16:39:57-08:00", "1996-12-20 00:39:57 UTC"),
        ("1990-12-31T23:59:60Z", "1990-12-31 23:59:59 UTC"),
        ("1990-12-31T15:59:60-08:00", "1990-12-31 23:59:59 UTC"),
        ("2026-12-23t14:00:00z", "2026-12-23 14:00:00 UTC"),
        ("2026-12-23 14:00:00Z", "2026-12-23 14:00:00 UTC"),
        ("2026-12-23T14:00:00-00:00", "2026-12-23 14:00:00 UTC"),
        ("2026-12-23T23:45:00+09:45", "2026-12-23 14:00:00 UTC"),
        (
            "2026-12-23T14:00:00.1234567891Z",
            "2026-12-23 14:00:00.123456789 UTC",
        ),
        ("2026-12-23 14:00:00 UTC", "2026-12-23 14:00:00 UTC"),
        ("2026-12-23 09:00 (UTC-05:00)", "2026-12-23 14:00:00 UTC"),
        // An offset makes a local time clear, even when it happens twice.
        ("2026-11-01T01:30:00-04:00", "2026-11-01 05:30:00 UTC"),
        ("2026-11-01T01:30:00-05:00", "2026-11-01 06:30:00 UTC"),
    ] {
        assert_eq!(only_moment(input, None, NEW_YORK).utc(), utc, "{input}");
    }
}

#[test]
fn leap_seconds_are_read_as_the_second_before() {
    for (input, zone) in [
        ("1990-12-31T23:59:60Z", "UTC"),
        ("1990-12-31 18:59:60", NEW_YORK),
    ] {
        match convert(input, None, zone) {
            Ok(Answer::FromDate { moments, note }) => {
                assert_eq!(moments[0].timestamp(Unit::Seconds), "662687999");
                assert_eq!(note, Some(Note::LeapSecond));
            }
            other => panic!("{input}: {other:?}"),
        }
    }
    for input in [
        "1990-12-30T23:59:60Z",
        "1990-12-31T22:59:60Z",
        "1990-12-31T23:59:60+01:00",
        "1990-12-31T23:59:61Z",
    ] {
        assert_eq!(error(input, "UTC"), TimestampError::NoSuchTime, "{input}");
    }
}

#[test]
fn a_local_time_that_does_not_exist_says_so() {
    assert_eq!(
        answer("2026-03-08 02:30", None, NEW_YORK),
        [
            "This local time does not exist in America/New_York. The clocks jump from \
             2026-03-08 02:00:00 to 2026-03-08 03:00:00, so type a time outside that gap."
        ]
    );
    assert_eq!(
        answer("2026-03-08 01:59:59.999999999", None, NEW_YORK)[1],
        "1772953199.999999999"
    );
    assert_eq!(
        answer("2026-03-08 02:00", None, NEW_YORK),
        answer("2026-03-08 02:30", None, NEW_YORK)
    );
    assert_eq!(answer("2026-03-08 03:00", None, NEW_YORK)[1], "1772953200");
}

#[test]
fn a_day_starts_at_its_first_moment() {
    for (date, zone, first, seconds) in [
        (
            "2026-12-23",
            NEW_YORK,
            "2026-12-23 00:00:00 (UTC-05:00)",
            "1798002000",
        ),
        // The clocks went from 23:30 on the day before to 00:30.
        (
            "1919-03-31",
            "America/Toronto",
            "1919-03-31 00:30:00 (UTC-04:00)",
            "-1601753400",
        ),
        // Midnight happened twice, and the first one counts.
        (
            "2025-11-02",
            "America/Havana",
            "2025-11-02 00:00:00 (UTC-04:00)",
            "1762056000",
        ),
    ] {
        let moment = only_moment(date, None, zone);
        assert_eq!(moment.local(), first);
        assert_eq!(moment.timestamp(Unit::Seconds), seconds);
    }
}

#[test]
fn a_day_that_a_country_skipped_does_not_exist() {
    assert_eq!(
        answer("2011-12-30", None, "Pacific/Apia"),
        [
            "This local time does not exist in Pacific/Apia. The clocks jump from \
             2011-12-30 00:00:00 to 2011-12-31 00:00:00, so type a time outside that gap."
        ]
    );
    assert_eq!(
        only_moment("2011-12-31", None, "Pacific/Apia").local(),
        "2011-12-31 00:00:00 (UTC+14:00)"
    );
}

#[test]
fn asks_when_day_and_month_are_not_clear() {
    for (input, choices) in [
        ("03/04/2026", &["2026-03-04", "2026-04-03"][..]),
        ("3.4.2026", &["2026-03-04", "2026-04-03"]),
        ("03-04-2026", &["2026-03-04", "2026-04-03"]),
        ("3/4/2026 09:00", &["2026-03-04 09:00", "2026-04-03 09:00"]),
        (
            "03/04/2026T09:00:00Z",
            &["2026-03-04T09:00:00Z", "2026-04-03T09:00:00Z"],
        ),
        ("25/12/2026", &["2026-12-25"]),
        ("12/25/2026", &["2026-12-25"]),
        ("5/5/2026", &["2026-05-05"]),
        ("02/29/2024", &["2024-02-29"]),
    ] {
        assert_eq!(answer(input, None, "UTC"), choices, "{input}");
        for choice in choices {
            only_moment(choice, None, "UTC");
        }
    }
    for (input, expected) in [
        ("13/13/2026", TimestampError::NoSuchDate),
        ("02/29/2026", TimestampError::NoSuchDate),
        ("03/04/2026 25:00", TimestampError::NoSuchTime),
        ("03/04/2026 soon", TimestampError::NotUnderstood),
        ("03/04/26", TimestampError::NotUnderstood),
        ("03/04.2026", TimestampError::NotUnderstood),
    ] {
        assert_eq!(error(input, "UTC"), expected, "{input}");
    }
}

#[test]
fn refuses_what_is_not_a_timestamp_or_a_date() {
    for (input, expected) in [
        ("", TimestampError::Empty),
        (" \t", TimestampError::Empty),
        ("tomorrow", TimestampError::NotUnderstood),
        ("1.79803E+12", TimestampError::NotUnderstood),
        ("1,798,034,400", TimestampError::NotUnderstood),
        ("1798034400.", TimestampError::NotUnderstood),
        (".5", TimestampError::NotUnderstood),
        ("--5", TimestampError::NotUnderstood),
        ("0x10", TimestampError::NotUnderstood),
        ("\u{0661}\u{0667}", TimestampError::NotUnderstood),
        ("2026-12", TimestampError::NotUnderstood),
        ("2026-1-2", TimestampError::NotUnderstood),
        ("26-12-23", TimestampError::NotUnderstood),
        ("2026-12-23T", TimestampError::NotUnderstood),
        ("2026-12-23 9:00", TimestampError::NotUnderstood),
        ("2026-12-23 09", TimestampError::NotUnderstood),
        ("2026-12-23 09:00.5", TimestampError::NotUnderstood),
        ("2026-12-23 09:00:00.", TimestampError::NotUnderstood),
        ("2026-12-23 09:00:00,5", TimestampError::NotUnderstood),
        ("2026-12-23 UTC", TimestampError::NotUnderstood),
        ("2026-12-23 09:00 (UTC-05:00", TimestampError::NotUnderstood),
        ("2026-12-23T09:00:00+0500", TimestampError::NotUnderstood),
        (
            "2026-12-23T09:00:00-05:00 UTC",
            TimestampError::NotUnderstood,
        ),
        (
            "2026-12-23T09:00:00+05:00:60",
            TimestampError::NotUnderstood,
        ),
        ("2026-12-23T09:00:00+24:00", TimestampError::NoSuchTime),
        ("2026-02-29", TimestampError::NoSuchDate),
        ("2026-13-01", TimestampError::NoSuchDate),
        ("2026-00-10", TimestampError::NoSuchDate),
        ("2026-12-23 24:00:00", TimestampError::NoSuchTime),
        ("2026-12-23 09:60", TimestampError::NoSuchTime),
        ("2026-12-23 é", TimestampError::NotUnderstood),
    ] {
        assert_eq!(error(input, "UTC"), expected, "{input:?}");
    }
}

#[test]
fn the_ends_of_the_calendar_have_a_clear_message() {
    let shown = |input| only_moment(input, Some(Unit::Seconds), "UTC").utc();
    assert_eq!(shown("253402207200"), "9999-12-30 22:00:00 UTC");
    assert_eq!(shown("-377705023201"), "-009999-01-02 01:59:59 UTC");
    for input in ["253402207201", "253402300800", "-377705023202"] {
        assert!(matches!(
            convert(input, Some(Unit::Seconds), "UTC"),
            Err(TimestampError::NumberOutOfRange { .. })
        ));
    }
    for input in [
        "9999-12-31 23:59:59",
        "9999-12-31T23:59:59Z",
        "-9999-01-01",
        "10000-01-01",
        "99999-01-01",
        "-010000-01-01",
        "-999999-01-01",
    ] {
        for zone in ["UTC", "Pacific/Kiritimati", "Pacific/Pago_Pago"] {
            assert_eq!(
                error(input, zone),
                TimestampError::DateOutOfRange,
                "{input}"
            );
        }
    }
    assert_eq!(
        only_moment("0000-01-01", None, "UTC").utc(),
        "0000-01-01 00:00:00 UTC"
    );
    assert_eq!(
        only_moment("-0044-03-15 12:00", None, "UTC").utc(),
        "-000044-03-15 12:00:00 UTC"
    );
}

#[test]
fn text_that_is_too_long_is_refused_at_once() {
    let digits = |count: usize| "1".repeat(count - 11);
    for (input, is_allowed) in [
        (format!("1700000000.{}", digits(MAX_CHARS)), true),
        (format!("1700000000.{}", digits(MAX_CHARS + 1)), false),
        (format!("\n 1700000000.{} ", digits(MAX_CHARS)), true),
        ("9".repeat(1_000_000), false),
        ("-".repeat(1_000_000), false),
        (format!("2026-12-23 {}", ":".repeat(1_000_000)), false),
        ("\u{5D0}".repeat(MAX_CHARS + 1), false),
    ] {
        let result = convert(&input, None, "UTC");
        assert_eq!(result.is_ok(), is_allowed, "{input:.40}");
        if !is_allowed {
            assert_eq!(result, Err(TimestampError::TooLong));
        }
    }
    assert_eq!(
        error(&"\u{5D0}".repeat(MAX_CHARS), "UTC"),
        TimestampError::NotUnderstood
    );
    assert_eq!(
        TimestampError::TooLong.to_string(),
        "This is too long to be a timestamp or a date. Paste only the timestamp or the date."
    );
}

/// A choice can be two characters longer than what was typed.
#[test]
fn a_choice_is_never_too_long_to_convert() {
    for length in MAX_CHARS - 3..=MAX_CHARS {
        let start = "3/4/2026 09:00:00.";
        let input = format!("{start}{}", "1".repeat(length - start.len()));
        match convert(&input, None, "UTC") {
            Ok(Answer::Ask { choices }) => {
                assert!(length <= MAX_CHARS - 2);
                for choice in choices {
                    only_moment(&choice, None, "UTC");
                }
            }
            other => {
                assert_eq!(other, Err(TimestampError::TooLong));
                assert!(length > MAX_CHARS - 2);
            }
        }
    }
}

#[test]
fn an_unknown_zone_is_an_error() {
    for zone in ["", "Mars/Olympus_Mons", "Etc/Unknown"] {
        assert_eq!(
            error("0", zone),
            TimestampError::UnknownZone(zone.to_owned())
        );
    }
}

/// Release 2026f of the IANA data says that Cuba keeps UTC-04:00 this winter.
/// Older data gives 09:00. Whether a newer release exists can only be checked
/// online, when the app is built.
#[test]
fn the_built_in_zones_are_not_older_than_2026f() {
    assert_eq!(
        only_moment("1798034400", None, "America/Havana").local(),
        "2026-12-23 10:00:00 (UTC-04:00)"
    );
}

fn any_zone() -> impl Strategy<Value = String> {
    let names: Vec<String> = TimeZoneDatabase::bundled()
        .available()
        .map(|name| name.as_str().to_owned())
        .filter(|name| bundled_zone(name).is_some())
        .collect();
    assert!(names.len() > 400);
    prop::sample::select(names)
}

fn any_timestamp() -> impl Strategy<Value = Timestamp> {
    let ends = Timestamp::MIN.as_nanosecond()..=Timestamp::MAX.as_nanosecond();
    // Half of them fall in the years with the most clock changes.
    let recent = -4_000_000_000_000_000_000..=4_000_000_000_000_000_000_i128;
    prop_oneof![ends, recent].prop_map(|value| Timestamp::from_nanosecond(value).unwrap())
}

fn any_unit() -> impl Strategy<Value = Unit> {
    prop::sample::select(Unit::ALL.to_vec())
}

proptest! {
    #[test]
    fn a_number_comes_back_unchanged(timestamp in any_timestamp(), unit in any_unit(), zone in any_zone()) {
        let moment = Moment::new(timestamp, &bundled_zone(&zone).unwrap());
        let number = moment.timestamp(unit);
        prop_assert_eq!(only_moment(&number, Some(unit), &zone), moment);
    }

    #[test]
    fn a_shown_date_reads_back_as_the_same_moment(timestamp in any_timestamp(), zone in any_zone()) {
        let moment = Moment::new(timestamp, &bundled_zone(&zone).unwrap());
        prop_assert_eq!(only_moment(&moment.local(), None, &zone), moment);
        prop_assert_eq!(only_moment(&moment.utc(), None, &zone), moment);
    }

    /// Without its offset, a local time that was shown gives the moment back,
    /// alone or as one of two.
    #[test]
    fn a_local_time_finds_its_moment(timestamp in any_timestamp(), zone in any_zone()) {
        let moment = Moment::new(timestamp, &bundled_zone(&zone).unwrap());
        let local = moment.local();
        let (time, _) = local.split_once(" (").unwrap();
        match convert(time, None, &zone) {
            Ok(Answer::FromDate { moments, note }) => {
                prop_assert!(moments.contains(&moment), "{} in {}", time, zone);
                prop_assert_eq!(moments.len() == 2, note == Some(Note::HappensTwice));
                prop_assert!(moments.is_sorted_by_key(|moment| moment.timestamp));
            }
            // Its other reading can be outside the range at the very ends.
            Err(TimestampError::DateOutOfRange) => {}
            other => prop_assert!(false, "{} in {} gave {:?}", time, zone, other),
        }
    }

    #[test]
    fn a_day_starts_right_after_another_day(timestamp in any_timestamp(), zone in any_zone()) {
        let rules = bundled_zone(&zone).unwrap();
        let date = rules.to_datetime(timestamp).date();
        let text = Moment::new(timestamp, &rules).local();
        let (text, _) = text.split_once(' ').unwrap();
        match convert(text, None, &zone) {
            Ok(Answer::FromDate { moments, .. }) => {
                let first = moments[0].timestamp;
                prop_assert!(first <= timestamp);
                prop_assert_eq!(rules.to_datetime(first).date(), date);
                if let Ok(before) = Timestamp::from_nanosecond(first.as_nanosecond() - 1) {
                    prop_assert!(rules.to_datetime(before).date() < date);
                }
            }
            Err(TimestampError::DateOutOfRange) => {}
            other => prop_assert!(false, "{} in {} gave {:?}", text, zone, other),
        }
    }

    #[test]
    fn never_panics(input in ".*", unit in prop::option::of(any_unit())) {
        let _ = convert(&input, unit, NEW_YORK);
    }

    #[test]
    fn never_panics_on_something_like_a_date(
        input in "[-+]?[0-9]{1,6}[-/.][0-9]{1,2}[-/.][0-9]{1,6}([Tt ][0-9]{1,2}:[0-9]{2}(:[0-9]{2}(\\.[0-9]{0,12})?)?)?([Zz]| UTC|[-+][0-9]{2}:[0-9]{2})?",
        zone in any_zone(),
    ) {
        let _ = convert(&input, None, &zone);
    }

    #[test]
    fn never_panics_on_something_like_a_number(
        input in "[-+]?[0-9]{0,40}(\\.[0-9]{0,40})?([eE][-+]?[0-9]{0,40})?",
        unit in any_unit(),
    ) {
        let _ = convert(&input, None, NEW_YORK);
        if let Some(number) = Decimal::read(&input) {
            let _ = number.timestamp(unit);
        }
    }
}
