//! The behavior of cronie and macOS is checked against their published source,
//! not by running them. The expected clock changes are those of the IANA time
//! zone database.

use std::str::FromStr;

use jiff::civil::{date, datetime};
use jiff::tz::{Offset, TimeZone, TimeZoneDatabase};
use proptest::prelude::*;
use proptest::sample::subsequence;

use super::*;

fn at(zone: &str, local: DateTime) -> ZonedDateTime {
    let zone = TimeZoneDatabase::bundled().get(zone).unwrap();
    local.to_zoned_datetime(zone).unwrap()
}

/// The clock of the example in the spec.
fn now() -> ZonedDateTime {
    at("Europe/London", datetime(2026, 12, 10, 0, 0, 0, 0))
}

fn explain(text: &str) -> CronExplanation {
    explain_cron(text, &now()).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn error(text: &str) -> String {
    match explain_cron(text, &now()) {
        Ok(explanation) => panic!("{text}: {explanation:?}"),
        Err(error) => error.to_string(),
    }
}

fn runs(reading: &Reading) -> &[Run] {
    match &reading.runs {
        Runs::Next(runs) => runs,
        other => panic!("{}: {other:?}", reading.text),
    }
}

fn run_texts(reading: &Reading) -> Vec<String> {
    runs(reading)
        .iter()
        .map(|run| format!("{} {}", run.date_text(), run.time_text()))
        .collect()
}

/// Each run as the time on the clock, the moment in UTC and the change.
fn changes(text: &str, now: &ZonedDateTime) -> Vec<(String, String, Option<ClockChange>)> {
    runs(&explain_cron(text, now).unwrap().reading)
        .iter()
        .map(|run| {
            (
                run.local.strftime("%d %H:%M").to_string(),
                run.at.timestamp().strftime("%d %H:%M").to_string(),
                run.clock_change,
            )
        })
        .collect()
}

#[test]
fn the_example_in_the_spec() {
    let explanation = explain("30 4 1,15 * 5");
    assert_eq!(explanation.zone, "Europe/London");
    assert_eq!(
        explanation.reading.text,
        "Runs at 04:30 on day 1 and 15 of the month, and also every Friday"
    );
    assert_eq!(
        run_texts(&explanation.reading),
        [
            "Fri 11 Dec 2026 04:30",
            "Tue 15 Dec 2026 04:30",
            "Fri 18 Dec 2026 04:30",
            "Fri 25 Dec 2026 04:30",
            "Fri 1 Jan 2027 04:30",
        ]
    );
    assert_eq!(explanation.other_reading, None);
    assert_eq!(explanation.notes, []);
    assert_eq!(explanation.command, None);

    let never = explain("0 0 30 2 *");
    assert_eq!(never.reading.runs, Runs::Never);
    assert_eq!(
        never.reading.text,
        "Never runs. No date in the next 50 years fits \"at 00:00 on day 30 of February\""
    );

    assert_eq!(
        run_texts(&explain("0 0 29 2 *").reading),
        [
            "Tue 29 Feb 2028 00:00",
            "Sun 29 Feb 2032 00:00",
            "Fri 29 Feb 2036 00:00",
            "Wed 29 Feb 2040 00:00",
            "Mon 29 Feb 2044 00:00",
        ]
    );
    assert_eq!(
        explain("0 9 * JUL WED").reading.text,
        "Runs at 09:00 every Wednesday in July"
    );
    assert_eq!(error("0 0 ? * 1"), "Cron does not know ?. Write * instead");
    assert_eq!(
        error("*/10 * * * * *"),
        "This schedule has six parts, but cron has five. If the first is for seconds or the last for years, leave it out"
    );
}

#[test]
fn schedules_in_words() {
    for (schedule, text) in [
        ("* * * * *", "every minute"),
        ("*/10 * * * *", "every 10 minutes"),
        ("*/35 * * * *", "at minute 0 and 35 of every hour"),
        (
            "*/7 * * * *",
            "every 7 minutes from minute 0 to 56 of every hour",
        ),
        (
            "1-59/2 * * * *",
            "every 2 minutes from minute 1 to 59 of every hour",
        ),
        ("* * * 1 *", "every minute in January"),
        ("* * 1 * *", "every minute on day 1 of the month"),
        ("* * * * 1", "every minute, every Monday"),
        ("* 9 * * *", "every minute from 09:00 to 09:59, every day"),
        (
            "*/15 9-17 * * 1-5",
            "every 15 minutes from 09:00 to 17:45, every day from Monday to Friday",
        ),
        (
            "*/10 1,5 * * *",
            "every 10 minutes in hour 1 and 5, every day",
        ),
        (
            "10-20 1,5,9 * * *",
            "at minute 10 to 20 of hour 1, 5 and 9, every day",
        ),
        (
            "5,50 9-17 * * *",
            "at minute 5 and 50 of each hour from 09:05 to 17:50, every day",
        ),
        ("30 * * * 1", "at minute 30 of every hour, every Monday"),
        (
            "0 */2 * * *",
            "every 2 hours from 00:00 to 22:00, every day",
        ),
        ("0 9-17 * * *", "every hour from 09:00 to 17:00, every day"),
        ("0 9,17 * * *", "at 09:00 and 17:00 every day"),
        (
            "0,30 8 * * 6,0",
            "at 08:00 and 08:30 every Saturday and Sunday",
        ),
        (
            "0 9 * * 1,3,5",
            "at 09:00 every Monday, Wednesday and Friday",
        ),
        (
            "0 9 * * 6,0,1",
            "at 09:00 every day from Saturday to Monday",
        ),
        ("0 0 1 1,7 *", "at 00:00 on day 1 of January and July"),
        (
            "0 0 1 1-3,5 *",
            "at 00:00 on day 1 of January to March and May",
        ),
        (
            "0 0 */2 * *",
            "at 00:00 on day 1 to 31 of the month in steps of 2",
        ),
        ("0 9 1-31 * *", "at 09:00 every day"),
        ("0 9 * * 0-6", "at 09:00 every day"),
        (
            "0 9 1-7 6 1",
            "at 09:00 on day 1 to 7 of June, and also every Monday in June",
        ),
        (
            "0 9 1 * 0-6",
            "at 09:00 on day 1 of the month, and also every day",
        ),
        (
            "0 0 1-7 * */8",
            "at 00:00 on day 1 to 7 of the month, but only if it is a Sunday",
        ),
        (
            "0 0 1 * */2",
            "at 00:00 on day 1 of the month, but only if it is a Tuesday, Thursday, Saturday or Sunday",
        ),
    ] {
        assert_eq!(
            explain(schedule).reading.text,
            format!("Runs {text}"),
            "{schedule}"
        );
    }
}

#[test]
fn short_forms_mean_five_parts() {
    for (name, schedule) in [
        ("@hourly", "0 * * * *"),
        ("@daily", "0 0 * * *"),
        ("@midnight", "0 0 * * *"),
        ("@weekly", "0 0 * * 0"),
        ("@monthly", "0 0 1 * *"),
        ("@yearly", "0 0 1 1 *"),
        ("@annually", "0 0 1 1 *"),
    ] {
        assert_eq!(explain(name), explain(schedule), "{name}");
    }
    let start = explain("@reboot /usr/bin/true");
    assert_eq!(start.reading.runs, Runs::AtStart);
    assert_eq!(start.command.as_deref(), Some("/usr/bin/true"));
    for name in ["@Daily", "@every", "@", "@reboots"] {
        assert_eq!(
            error(name),
            format!(
                "{name} is not known. Use @hourly, @daily, @midnight, @weekly, @monthly, @yearly, @annually or @reboot"
            )
        );
    }
}

#[test]
fn names_numbers_and_steps_mean_the_same() {
    for (one, other) in [
        ("0 0 * jan-mar,OCT mon,WED-fri", "0 0 * 1-3,10 1,3-5"),
        ("0 0 * * SuN", "0 0 * * 0"),
        ("0 0 * * 7", "0 0 * * 0"),
        ("0 0 * * 0-7", "0 0 * * 0-6"),
        ("0 0 * * 1-7", "0 0 * * 1,2,3,4,5,6,0"),
        ("*/35 * * * *", "0,35 * * * *"),
        ("*/99999999999999999999 * * * *", "0 * * * *"),
        ("00 009 * * *", "0 9 * * *"),
        ("\t0  9\u{a0}* * *  ", "0 9 * * *"),
        ("0 0 1,1,1-1 * *", "0 0 1 * *"),
    ] {
        assert_eq!(explain(one), explain(other), "{one}");
    }
}

#[test]
fn a_step_without_a_range_goes_to_the_end() {
    let explanation = explain("5/15 * * * *");
    assert_eq!(explanation.reading, explain("5-59/15 * * * *").reading);
    assert_eq!(
        explanation.reading.text,
        "Runs at minute 5, 20, 35 and 50 of every hour"
    );
    assert_eq!(
        explanation.notes[0].to_string(),
        "In the part for the minute, macOS accepts 5/15, but cronie refuses it. 5-59/15 means the same in both"
    );
    assert_eq!(
        explain("0 0 * mar/3 *").notes[0].to_string(),
        "In the part for the month, macOS accepts mar/3, but cronie refuses it. 3-12/3 means the same in both"
    );
}

#[test]
fn notes_name_their_part_and_come_once() {
    let notes = |text: &str| -> Vec<String> {
        let notes = explain(text).notes;
        notes.iter().map(CronNote::to_string).collect()
    };
    assert_eq!(
        notes("0/5 0/5 * * *"),
        [
            "In the part for the minute, macOS accepts 0/5, but cronie refuses it. 0-59/5 means the same in both",
            "In the part for the hour, macOS accepts 0/5, but cronie refuses it. 0-23/5 means the same in both",
        ]
    );
    assert_eq!(notes("0,5/15,30,5/15 9 * * *").len(), 1);
    assert_eq!(notes("5/15,6/15 9 * * *").len(), 2);
    assert_eq!(notes("0 9 * * fri-sun,sat-sun,fri-sun").len(), 2);
}

#[test]
fn a_part_has_a_longest_length() {
    let every_minute: Vec<String> = (0..60).map(|minute| minute.to_string()).collect();
    let twice = format!("{0},{0}", every_minute.join(","));
    assert_eq!(
        explain(&format!("{twice} * * * *")).reading,
        explain("* * * * *").reading
    );
    assert_eq!(
        error(&format!("0 {}5/15 * * *", "5/15,".repeat(200_000))),
        "The part for the hour is too long. List each value only once"
    );
    // The command can be as long as it likes.
    let command = "x".repeat(10_000);
    assert_eq!(
        explain(&format!("0 5 * * * {command}")).command,
        Some(command)
    );
}

#[test]
fn a_range_to_sunday_works_only_in_cronie() {
    for (range, better) in [("fri-sun", "5-7"), ("5-0", "5-7"), ("MON-SUN", "1-7")] {
        let explanation = explain(&format!("0 9 * * {range}"));
        assert_eq!(
            explanation.reading,
            explain(&format!("0 9 * * {better}")).reading
        );
        assert_eq!(
            explanation.notes[0].to_string(),
            format!(
                "cronie accepts {range}, but on macOS it matches no day. {better} means the same in both"
            )
        );
    }
    assert_eq!(explain("0 9 * * sun-fri").notes, []);
}

#[test]
fn a_day_part_that_starts_with_a_star_has_two_readings() {
    let explanation = explain("0 0 */2 * 1");
    assert_eq!(
        explanation.reading.text,
        "Runs at 00:00 on day 1 to 31 of the month in steps of 2, but only if it is a Monday"
    );
    assert_eq!(
        run_texts(&explanation.reading)[..2],
        ["Mon 21 Dec 2026 00:00", "Mon 11 Jan 2027 00:00"]
    );
    let other = explanation.other_reading.unwrap();
    assert_eq!(
        other.text,
        "Runs at 00:00 on day 1 to 31 of the month in steps of 2, and also every Monday"
    );
    assert_eq!(
        run_texts(&other)[..3],
        [
            "Fri 11 Dec 2026 00:00",
            "Sun 13 Dec 2026 00:00",
            "Mon 14 Dec 2026 00:00"
        ]
    );
    assert_eq!(explanation.notes, [CronNote::TwoReadings]);

    // A whole * is the same everywhere, and so are two parts without one.
    for text in [
        "0 0 * * 1",
        "0 0 *,5 * 1",
        "0 0 1 * *",
        "0 0 1 * 1",
        "0 0 */2 * *",
        "0 0 */1 * 0-6",
    ] {
        assert_eq!(explain(text).other_reading, None, "{text}");
    }
    // This allows every day, but a program that looks for a whole * differs.
    let every = explain("0 0 */1 * 1");
    assert_eq!(every.reading.text, "Runs at 00:00 every Monday");
    assert!(every.other_reading.is_some());
}

#[test]
fn the_rest_of_the_line_is_the_command() {
    for (text, command) in [
        (
            "0 5 * * * /usr/bin/backup --all  2>&1",
            "/usr/bin/backup --all  2>&1",
        ),
        ("17 * * * * root cd / && run", "root cd / && run"),
        ("0 5 * * * w", "w"),
        ("0 5 * * * monday", "monday"),
        ("@daily 5", "5"),
        ("0 5 * * 1-5 # every weekday", "# every weekday"),
        ("0 5 * * 1-5 #weekday", "#weekday"),
        ("0 5 * * 1-5 #2", "#2"),
        ("0 5 * * 1-5 #", "#"),
    ] {
        assert_eq!(explain(text).command.as_deref(), Some(command), "{text}");
    }
    for text in [
        "0 0 0 * * MON",
        "0 0 12 1 * ? 2026",
        "0 0 * * * 2026",
        "0 0 0 1 * L",
        "0 0 0 1 * MON#2",
        "0 0 0 * * 5#3",
        "0 0 0 1 jan-mar mon,FRI",
    ] {
        assert!(
            error(text).starts_with("This schedule has six parts"),
            "{text}"
        );
    }
}

#[test]
fn what_cannot_be_read_is_refused_with_a_reason() {
    for (text, message) in [
        ("", "Type a cron schedule, such as 30 4 * * 1"),
        (
            "0 0 * * *\n0 1 * * *",
            "This has several lines. Choose one schedule",
        ),
        (
            "# 0 0 * * *",
            "Cron skips lines that start with #. Leave out the # to explain this one",
        ),
        (
            "0 0 *",
            "A cron schedule has five parts, such as 30 4 * * 1. This one has 3",
        ),
        (
            "60 0 * * *",
            "60 does not fit the minute, which goes from 0 to 59",
        ),
        (
            "0 24 * * *",
            "24 does not fit the hour, which goes from 0 to 23",
        ),
        (
            "0 0 0 * *",
            "0 does not fit the day of the month, which goes from 1 to 31",
        ),
        (
            "0 0 * 1-13 *",
            "13 does not fit the month, which goes from 1 to 12",
        ),
        (
            "0 0 * * 8",
            "8 does not fit the day of the week, which goes from 0 to 7",
        ),
        (
            "0 99999999999999999999999 * * *",
            "99999999999999999999... does not fit the hour, which goes from 0 to 23",
        ),
        (
            "0 17-9 * * *",
            "17-9 in the part for the hour runs backward. List the values one by one instead",
        ),
        (
            "0 0 * * fri-mon",
            "fri-mon in the part for the day of the week runs backward. List the values one by one instead",
        ),
        (
            "*/0 * * * *",
            "The step after / in the part for the minute has to be 1 or more",
        ),
        (
            "0 mon * * *",
            "mon is a name for another part, not for the hour",
        ),
        (
            "0 0 * tue *",
            "tue is a name for another part, not for the month",
        ),
        (
            "0 0 * july *",
            "july in the part for the month cannot be read. Use forms such as 1, JAN, 1,7, 6-8 or */3",
        ),
        (
            "0, 0 * * *",
            "0, in the part for the minute cannot be read. Use forms such as 0, 0,30, 10-20 or */5",
        ),
        (
            "+5 0 * * *",
            "+5 in the part for the minute cannot be read. Use forms such as 0, 0,30, 10-20 or */5",
        ),
        (
            "0 0 L * *",
            "Cron cannot look for the last day, so L does not work. Write the days instead",
        ),
        (
            "0 0 * * 5L",
            "Cron cannot look for the last day, so L does not work. Write the days instead",
        ),
        (
            "0 0 15W * *",
            "Cron cannot look for the nearest weekday, so W does not work. Write the days instead",
        ),
        (
            "0 0 * * 5#3",
            "Cron cannot count weekdays in a month, so # does not work. Write a day range and a weekday check in the command instead",
        ),
        (
            "0~30 0 * * *",
            "~ picks a random time in some cron programs, so its runs cannot be listed. Write a number instead",
        ),
    ] {
        assert_eq!(error(text), message, "{text}");
    }
    for text in [
        "1-2-3 * * * *",
        "/5 * * * *",
        "*/ * * * *",
        "** * * * *",
        "*-5 * * * *",
        "1,,2 * * * *",
        "1/2/3 * * * *",
        "é * * * *",
        "٣ * * * *",
    ] {
        assert!(
            error(text).contains("in the part for the minute cannot be read"),
            "{text}"
        );
    }
}

#[test]
fn hidden_characters_are_named_or_ignored() {
    for (text, start) in [
        (
            "3\u{feff}0 4 * * 1",
            "3<U+FEFF>0 in the part for the minute",
        ),
        (
            "3\u{1b}[31m 4 * * 1",
            "3<U+001B>[31m in the part for the minute",
        ),
        ("30 4\0 * * 1", "4<U+0000> in the part for the hour"),
        ("@dai\u{202e}ly", "@dai<U+202E>ly is not known"),
    ] {
        assert!(error(text).starts_with(start), "{}", error(text));
    }
    for text in ["\u{feff}30 4 * * 1", " \u{200e}\u{200b} 30 4 * * 1\n"] {
        assert_eq!(explain(text), explain("30 4 * * 1"), "{text:?}");
    }
    // Nothing is taken from the end, because a command can end with an emoji.
    let heart = "echo \u{2764}\u{fe0f}";
    assert_eq!(
        explain(&format!("30 4 * * 1 {heart}")).command.as_deref(),
        Some(heart)
    );
    assert_eq!(explain_cron("\u{feff}", &now()), Err(CronError::Empty));
}

#[test]
fn the_time_zone_is_the_one_of_the_clock() {
    let utc = datetime(2026, 7, 1, 12, 0, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    let explanation = explain_cron("0 9 * * *", &utc).unwrap();
    assert_eq!(explanation.zone, "UTC");
    assert_eq!(
        runs(&explanation.reading)[0].at.to_string(),
        "2026-07-02T09:00:00+00:00[UTC]"
    );

    let kolkata = utc.with_time_zone(TimeZoneDatabase::bundled().get("Asia/Kolkata").unwrap());
    let explanation = explain_cron("0 9 * * *", &kolkata).unwrap();
    assert_eq!(explanation.zone, "Asia/Kolkata");
    assert_eq!(
        runs(&explanation.reading)[0].at.to_string(),
        "2026-07-02T09:00:00+05:30[Asia/Kolkata]"
    );

    let fixed = utc.with_time_zone(TimeZone::fixed(Offset::from_hours(-3).unwrap()));
    assert_eq!(explain_cron("0 9 * * *", &fixed).unwrap().zone, "-03");
}

/// British clocks go forward on 28 March 2027 at 01:00.
#[test]
fn a_time_that_the_clock_skips() {
    let now = at("Europe/London", datetime(2027, 3, 27, 12, 0, 0, 0));
    let skipped = Some(ClockChange::Skipped);
    assert_eq!(
        changes("30 1 * * *", &now)[..2],
        [
            ("28 01:30".to_owned(), "28 01:00".to_owned(), skipped),
            ("29 01:30".to_owned(), "29 00:30".to_owned(), None),
        ]
    );
    // 01:00 itself is skipped too, and 02:00 comes at the same moment.
    assert_eq!(
        changes("0 1,2 28 3 *", &now)[..2],
        [
            ("28 01:00".to_owned(), "28 01:00".to_owned(), skipped),
            ("28 02:00".to_owned(), "28 01:00".to_owned(), None),
        ]
    );
    // A job for every hour has no run in the hour that does not exist.
    let late = at("Europe/London", datetime(2027, 3, 28, 0, 0, 0, 0));
    assert_eq!(
        changes("30 * * * *", &late)[..3],
        [
            ("28 00:30".to_owned(), "28 00:30".to_owned(), None),
            ("28 02:30".to_owned(), "28 01:30".to_owned(), None),
            ("28 03:30".to_owned(), "28 02:30".to_owned(), None),
        ]
    );
}

/// British clocks go back on 25 October 2026 at 02:00.
#[test]
fn a_time_that_comes_twice() {
    let now = at("Europe/London", datetime(2026, 10, 25, 0, 0, 0, 0));
    let repeated = Some(ClockChange::Repeated);
    assert_eq!(
        changes("30 1 * * *", &now)[..2],
        [
            ("25 01:30".to_owned(), "25 00:30".to_owned(), repeated),
            ("26 01:30".to_owned(), "26 01:30".to_owned(), None),
        ]
    );
    let both = Some(ClockChange::BothTimes);
    assert_eq!(
        changes("30 * * * *", &now)[..4],
        [
            ("25 00:30".to_owned(), "24 23:30".to_owned(), None),
            ("25 01:30".to_owned(), "25 00:30".to_owned(), both),
            ("25 01:30".to_owned(), "25 01:30".to_owned(), both),
            ("25 02:30".to_owned(), "25 02:30".to_owned(), None),
        ]
    );
    // Runs are in the order of time: 01:10, 01:40, and then both again.
    let times: Vec<String> = changes("10,40 */1 * * *", &now)
        .into_iter()
        .map(|(local, ..)| local)
        .collect();
    assert_eq!(
        times,
        ["25 00:10", "25 00:40", "25 01:10", "25 01:40", "25 01:10"]
    );

    // Between the two times, only the second one is still to come.
    let between = "2026-10-25T00:45:00Z".parse::<Timestamp>().unwrap();
    let between = between.to_zoned_datetime(now.time_zone().clone());
    assert_eq!(
        changes("30 1 * * *", &between)[0],
        ("25 01:30".to_owned(), "25 01:30".to_owned(), repeated)
    );
}

#[test]
fn unusual_clock_changes() {
    // Lord Howe Island goes forward by 30 minutes, on 3 October 2027 at 02:00.
    let now = at("Australia/Lord_Howe", datetime(2027, 10, 3, 0, 0, 0, 0));
    assert_eq!(
        changes("15 2 * * *", &now)[0],
        (
            "03 02:15".to_owned(),
            "02 15:30".to_owned(),
            Some(ClockChange::Skipped)
        )
    );
    assert_eq!(changes("45 2 * * *", &now)[0].2, None);

    // Samoa left out 30 December 2011.
    let now = at("Pacific/Apia", datetime(2011, 12, 29, 13, 0, 0, 0));
    assert_eq!(
        changes("0 12 * * *", &now)[..2],
        [
            (
                "30 12:00".to_owned(),
                "30 10:00".to_owned(),
                Some(ClockChange::Skipped)
            ),
            ("31 12:00".to_owned(), "30 22:00".to_owned(), None),
        ]
    );

    // In Cuba the clocks go back from 01:00 to 00:00, on 7 November 2027.
    let now = at("America/Havana", datetime(2027, 11, 6, 12, 0, 0, 0));
    assert_eq!(
        changes("0 0 * * *", &now)[0],
        (
            "07 00:00".to_owned(),
            "07 04:00".to_owned(),
            Some(ClockChange::Repeated)
        )
    );
}

/// Greenland went back from midnight to 23:00 on 27 October 2024.
#[test]
fn a_change_that_goes_back_to_the_day_before() {
    let now = at("America/Nuuk", datetime(2024, 10, 26, 20, 0, 0, 0));
    let both = Some(ClockChange::BothTimes);
    assert_eq!(
        changes("30 * * * *", &now),
        [
            ("26 20:30".to_owned(), "26 21:30".to_owned(), None),
            ("26 21:30".to_owned(), "26 22:30".to_owned(), None),
            ("26 22:30".to_owned(), "26 23:30".to_owned(), None),
            ("26 23:30".to_owned(), "27 00:30".to_owned(), both),
            ("26 23:30".to_owned(), "27 01:30".to_owned(), both),
        ]
    );

    // Newfoundland went back from 00:01 to 23:01 on 7 November 2010, so half a
    // minute after midnight a run of the day before was still to come.
    let midnight = "2010-11-07T02:30:30Z".parse::<Timestamp>().unwrap();
    let newfoundland = TimeZoneDatabase::bundled().get("America/St_Johns").unwrap();
    let midnight = midnight.to_zoned_datetime(newfoundland);
    assert_eq!(midnight.date(), date(2010, 11, 7));
    assert_eq!(
        changes("30 23 * * *", &midnight)[0],
        (
            "06 23:30".to_owned(),
            "07 03:00".to_owned(),
            Some(ClockChange::Repeated)
        )
    );
}

#[test]
fn few_runs_and_far_dates() {
    // 29 February is a Sunday only every 28 years.
    let few = explain("0 0 29 2 */7");
    assert_eq!(
        run_texts(&few.reading),
        ["Sun 29 Feb 2032 00:00", "Sun 29 Feb 2060 00:00"]
    );
    assert_eq!(few.notes, [CronNote::TwoReadings, CronNote::FewRuns]);
    assert_eq!(
        CronNote::FewRuns.to_string(),
        "There are no other runs in the next 50 years"
    );

    let far = datetime(9998, 1, 1, 0, 0, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    assert_eq!(explain_cron("* * * * *", &far), Err(CronError::TooLate));
    // 2100 is not a leap year.
    let century = datetime(2096, 3, 1, 0, 0, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap();
    assert_eq!(
        run_texts(&explain_cron("0 0 29 2 *", &century).unwrap().reading)[0],
        "Fri 29 Feb 2104 00:00"
    );
}

#[test]
fn clock_changes_are_explained() {
    for (change, word) in [
        (ClockChange::Skipped, "skip this time"),
        (ClockChange::Repeated, "cronie runs it once"),
        (ClockChange::BothTimes, "both times"),
    ] {
        assert!(change.to_string().contains(word));
    }
}

/// A part that croner reads in the same way: no `*/2` in the day parts, and no
/// `5/15` at all.
fn part(part: Part) -> impl Strategy<Value = String> {
    let (low, high) = (part.lowest(), part.highest());
    let day = matches!(part, Part::DayOfMonth | Part::Weekday);
    let range = (low..=high, low..=high).prop_map(|(a, b)| (a.min(b), a.max(b)));
    let item = prop_oneof![
        3 => (low..=high).prop_map(|value| value.to_string()),
        2 => range.clone().prop_map(|(a, b)| format!("{a}-{b}")),
        1 => (range, 1..20_u8).prop_map(|((a, b), step)| format!("{a}-{b}/{step}")),
    ];
    let step = (1..70_u8).prop_map(move |step| {
        if day {
            "*".to_owned()
        } else {
            format!("*/{step}")
        }
    });
    prop_oneof![
        2 => Just("*".to_owned()),
        1 => step,
        3 => prop::collection::vec(item, 1..4).prop_map(|items| items.join(",")),
    ]
}

fn schedule() -> impl Strategy<Value = String> {
    (
        part(Part::Minute),
        part(Part::Hour),
        part(Part::DayOfMonth),
        part(Part::Month),
        part(Part::Weekday),
    )
        .prop_map(|(minute, hour, day, month, weekday)| {
            format!("{minute} {hour} {day} {month} {weekday}")
        })
}

fn any_date() -> impl Strategy<Value = Date> {
    (1970..2200_i16, 1..=12_i8, 1..=31_i8).prop_filter_map("a real date", |(year, month, day)| {
        Date::new(year, month, day).ok()
    })
}

fn read(text: &str) -> (Schedule, bool) {
    let schedule = Schedule::read(&mut { text }, &mut Vec::new()).unwrap();
    let both = schedule.day.starts_with_star || schedule.weekday.starts_with_star;
    (schedule, both)
}

proptest! {
    #[test]
    fn croner_agrees_on_dates_and_times(text in schedule(), date in any_date()) {
        let theirs = croner::Cron::from_str(&text).unwrap().pattern;
        let (ours, both) = read(&text);
        let weekday = [
            croner::Weekday::Sunday,
            croner::Weekday::Monday,
            croner::Weekday::Tuesday,
            croner::Weekday::Wednesday,
            croner::Weekday::Thursday,
            croner::Weekday::Friday,
            croner::Weekday::Saturday,
        ][usize::try_from(date.weekday().to_sunday_zero_offset()).unwrap()];
        let (month, day) = (u32::from(date.month().unsigned_abs()), u32::from(date.day().unsigned_abs()));
        prop_assert_eq!(
            ours.matches(date, both),
            theirs.month_match(month).unwrap()
                && theirs.day_match(i32::from(date.year()), month, day, weekday).unwrap()
        );
        for hour in 0..24_i8 {
            prop_assert_eq!(ours.hour.has(hour), theirs.hour_match(u32::from(hour.unsigned_abs())).unwrap());
        }
        for minute in 0..60_i8 {
            prop_assert_eq!(ours.minute.has(minute), theirs.minute_match(u32::from(minute.unsigned_abs())).unwrap());
        }
    }

    /// Looks at each minute of 40 days, in a zone and at a time with a clock
    /// change, and compares what a cron for wildcard jobs would do.
    #[test]
    fn no_run_is_left_out(
        minutes in subsequence((0..60_u8).collect::<Vec<_>>(), 1..4),
        weekdays in subsequence((0..7_u8).collect::<Vec<_>>(), 1..7),
        month in 1..=12_i8,
        zone in prop::sample::select(vec!["Europe/London", "America/Havana", "Australia/Lord_Howe", "America/Nuuk", "UTC"]),
    ) {
        let list = |values: &[u8]| values.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
        let text = format!("{} * * * {}", list(&minutes), list(&weekdays));
        let now = at(zone, date(2026, month, 20).at(0, 0, 0, 0));
        let mut expected = Vec::new();
        let mut moment = now.clone();
        while expected.len() < RUNS {
            moment = moment.checked_add(1.minute()).unwrap();
            let weekday = moment.weekday().to_sunday_zero_offset().unsigned_abs();
            if minutes.contains(&moment.minute().unsigned_abs()) && weekdays.contains(&weekday) {
                expected.push(moment.timestamp());
            }
        }
        let explanation = explain_cron(&text, &now).unwrap();
        let found: Vec<Timestamp> = runs(&explanation.reading).iter().map(|run| run.at.timestamp()).collect();
        prop_assert_eq!(found, expected, "{} {}", text, now);
    }

    #[test]
    fn runs_come_later_and_in_order(text in schedule(), date in any_date(), hour in 0..24_i8) {
        let now = at("Europe/London", date.at(hour, 30, 0, 0));
        let (schedule, both) = read(&text);
        let explanation = explain_cron(&text, &now).unwrap();
        prop_assert_eq!(explain_cron(&format!("{text} run it"), &now).unwrap().reading, explanation.reading.clone());
        if let Runs::Next(runs) = &explanation.reading.runs {
            prop_assert!(!runs.is_empty() && runs.len() <= RUNS);
            prop_assert!(runs.is_sorted_by_key(|run| run.at.timestamp()));
            for run in runs {
                prop_assert!(run.at > now);
                prop_assert!(schedule.matches(run.local.date(), both));
                prop_assert!(schedule.hour.has(run.local.hour()) && schedule.minute.has(run.local.minute()));
                prop_assert_eq!(run.clock_change == Some(ClockChange::Skipped), run.at.datetime() != run.local);
            }
        }
    }

    #[test]
    fn no_text_panics(text in any::<String>(), parts in "[0-9*,/a-zA-Z?#~@ -]{0,40}") {
        let _ = explain_cron(&text, &now());
        let _ = explain_cron(&parts, &now());
    }
}
