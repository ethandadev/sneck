use std::cell::Cell;

use proptest::prelude::*;

use super::*;

const POINT: Separators = Separators {
    decimal: '.',
    group: ',',
};
const COMMA: Separators = Separators {
    decimal: ',',
    group: '.',
};
const SPACE: Separators = Separators {
    decimal: ',',
    group: '\u{a0}',
};

fn sort(text: &str, by: SortBy, direction: Direction) -> SortedLines {
    sort_lines(text, by, direction, &|| false).unwrap()
}

fn alphabet(language: &str, text: &str) -> String {
    sort(text, SortBy::Alphabet { language }, Direction::Ascending).text
}

/// What is read in a line, or an empty text if there is no number.
fn read(line: &str, separators: Separators) -> String {
    let sorted = sort(line, SortBy::Number(separators), Direction::Ascending);
    assert_eq!(sorted.text, line);
    sorted.numbers[0].clone().unwrap_or_default()
}

#[test]
fn sorts_a_to_z_in_the_order_of_the_language() {
    let text = "Zebra\néclair\napple\nBanana";
    assert_eq!(alphabet("en", text), "apple\nBanana\néclair\nZebra");
    let text = "Zebra\nÖl\napple";
    assert_eq!(alphabet("sv", text), "apple\nZebra\nÖl");
    assert_eq!(alphabet("de", text), "apple\nÖl\nZebra");
    assert_eq!(alphabet("de-DE", "Öl\nOf"), "Of\nÖl");
    assert_eq!(alphabet("de-DE-u-co-phonebk", "Of\nÖl"), "Öl\nOf");
}

#[test]
fn takes_the_name_of_a_windows_locale() {
    assert_eq!(alphabet("de-DE_phoneb", "Of\nÖl"), "Öl\nOf");
    assert_eq!(alphabet("es-ES", "ch\ncz"), "ch\ncz");
    assert_eq!(alphabet("es-ES_tradnl", "ch\ncz"), "cz\nch");
    // One stroke, two strokes. By sound, 丁 (ding) is before 一 (yi).
    assert_eq!(alphabet("zh-CN", "一\n丁"), "丁\n一");
    assert_eq!(alphabet("zh-CN_stroke", "丁\n一"), "一\n丁");
    // By sound in Bopomofo, ㄅ in 波 is before ㄢ in 安.
    assert_eq!(alphabet("zh-TW_pronun", "安\n波"), "波\n安");
    // The radical of 安 has fewer strokes than the one of 波.
    assert_eq!(alphabet("ja-JP_radstr", "波\n安"), "安\n波");
    // There is no special order for these, so the usual one is used.
    assert_eq!(alphabet("hu-HU_technl", "cz\ncs"), "cz\ncs");
    assert_eq!(alphabet("ka-GE_modern", "ბ\nა"), "ა\nბ");
    assert_eq!(alphabet("zh-CN_phoneb", "一\n丁"), "丁\n一");
}

#[test]
fn says_when_the_order_of_a_language_is_not_known() {
    let general = |language| {
        let by = SortBy::Alphabet { language };
        sort("b\na", by, Direction::Ascending).general_order
    };
    for language in ["xx", "tlh", "qq-Latn-XX", "haw", "se", "bo", "und"] {
        assert!(general(language), "{language}");
    }
    for language in [
        "en",
        "en-US",
        "sv",
        "de-DE_phoneb",
        "zh-Hant-TW",
        "yue-Hant-HK",
    ] {
        assert!(!general(language), "{language}");
    }
    assert!(!sort("b\na", SortBy::Length, Direction::Ascending).general_order);
}

#[test]
fn cantonese_is_sorted_like_chinese() {
    let text = "丁\n七\n一";
    for (cantonese, chinese) in [
        ("yue", "zh-Hant"),
        ("yue-Hant-HK", "zh-Hant-HK"),
        ("yue-CN", "zh-CN"),
        ("yue-Hans", "zh-Hans"),
    ] {
        assert_eq!(alphabet(cantonese, text), alphabet(chinese, text));
    }
    assert_ne!(alphabet("yue", text), alphabet("yue-CN", text));
}

/// Fails if a newer version of the data has other languages than the lists.
#[test]
fn the_lists_of_languages_fit_the_data() {
    let key = |keys: &Keys, text: &str| match keys.of(text) {
        Some(Key::Alphabet(key)) => key,
        _ => unreachable!(),
    };
    // Letters of every script with an order of its own, and pairs of Latin ones.
    let mut samples: Vec<String> = ('\u{c0}'..'\u{1800}')
        .step_by(3)
        .chain('一'..'\u{4e80}')
        .chain(['ŉ'])
        .map(String::from)
        .collect();
    for first in 'a'..='z' {
        for second in
            "abglmnpdjstwyzhkŋ'ʻ\u{301}\u{302}\u{303}\u{306}\u{308}\u{30c}\u{323}\u{327}\u{328}"
                .chars()
        {
            samples.push(format!("{first}{second}"));
        }
        samples.push(format!("{first}\u{308}z"));
    }
    let order = |language: &str| {
        let keys = Keys::new(SortBy::Alphabet { language }).unwrap();
        let mut sorted: Vec<_> = samples
            .iter()
            .map(|text| (key(&keys, text), text))
            .collect();
        sorted.sort();
        sorted.into_iter().map(|(_, text)| text).collect::<Vec<_>>()
    };
    let general = order("und");
    let fits = |language: &&str| order(language) == general;
    let general_only: Vec<_> = OWN_ORDER.into_iter().filter(|l| fits(l)).collect();
    let own_only: Vec<_> = GENERAL_ORDER.into_iter().filter(|l| !fits(l)).collect();
    assert_eq!((general_only, own_only), (vec![], vec![]));
}

#[test]
fn sorts_by_number() {
    let text = "10 apples\n9 pears\nnone\n-2 plums\n9.5 figs";
    let up = sort(text, SortBy::Number(POINT), Direction::Ascending);
    assert_eq!(up.text, "-2 plums\n9 pears\n9.5 figs\n10 apples\nnone");
    let numbers: Vec<_> = up.numbers.iter().map(Option::as_deref).collect();
    assert_eq!(
        numbers,
        [Some("-2"), Some("9"), Some("9.5"), Some("10"), None]
    );
    let down = sort(text, SortBy::Number(POINT), Direction::Descending);
    assert_eq!(down.text, "10 apples\n9.5 figs\n9 pears\n-2 plums\nnone");
}

#[test]
fn sorts_by_visible_characters() {
    let text = "four\n👨\u{200d}👩\u{200d}👧\ne\u{301}e\u{301}\nabc";
    let up = sort(text, SortBy::Length, Direction::Ascending);
    assert_eq!(
        up.text,
        "👨\u{200d}👩\u{200d}👧\ne\u{301}e\u{301}\nabc\nfour"
    );
    assert!(up.numbers.is_empty());
}

#[test]
fn blank_lines_and_lines_without_a_number_go_last_in_both_directions() {
    let text = "b1\n\nx\n \t\na2\ny";
    let number = SortBy::Number(POINT);
    assert_eq!(
        sort(text, number, Direction::Ascending).text,
        "b1\na2\nx\ny\n\n \t"
    );
    assert_eq!(
        sort(text, number, Direction::Descending).text,
        "a2\nb1\nx\ny\n\n \t"
    );
    let language = SortBy::Alphabet { language: "en" };
    assert_eq!(
        sort("b\n\na", language, Direction::Descending).text,
        "b\na\n"
    );
    // The empty line that is last now has an entry of its own.
    let sorted = sort("b\n\n1", number, Direction::Ascending);
    assert_eq!(sorted.text, "1\nb\n");
    assert_eq!(sorted.numbers, [Some("1".to_owned()), None, None]);
    assert_eq!(
        sort("bb\n\na", SortBy::Length, Direction::Ascending).text,
        "a\nbb\n"
    );
}

#[test]
fn keeps_equal_lines_in_order_in_both_directions() {
    let text = "1 b\n2 c\n1 a\n2 a\n1.0 c";
    let number = SortBy::Number(POINT);
    assert_eq!(
        sort(text, number, Direction::Ascending).text,
        "1 b\n1 a\n1.0 c\n2 c\n2 a"
    );
    assert_eq!(
        sort(text, number, Direction::Descending).text,
        "2 c\n2 a\n1 b\n1 a\n1.0 c"
    );
    // Both forms of é are the same letter.
    let accents = "\u{e9}\ne\u{301}\n\u{e9}";
    let language = SortBy::Alphabet { language: "en" };
    assert_eq!(sort(accents, language, Direction::Descending).text, accents);
}

#[test]
fn keeps_the_final_line_break_as_it_was() {
    assert_eq!(alphabet("en", "b\na"), "a\nb");
    assert_eq!(alphabet("en", "b\na\n"), "a\nb\n");
    assert_eq!(alphabet("en", "c\r\nb\r\na"), "a\r\nb\r\nc");
    assert_eq!(alphabet("en", ""), "");
}

#[test]
fn a_minus_sign_counts_only_at_the_start_or_after_a_space() {
    assert_eq!(read("-5", POINT), "-5");
    assert_eq!(read("cold -5 out", POINT), "-5");
    assert_eq!(read("\u{2212}5", POINT), "-5");
    assert_eq!(read("file-5", POINT), "5");
    assert_eq!(read("- 5", POINT), "5");
    assert_eq!(read("--5", POINT), "5");
    assert_eq!(read("-0.0", POINT), "0");
}

#[test]
fn unseen_marks_before_a_number_do_not_matter() {
    let sorted = sort(
        "\u{feff}.5\n1\n.25",
        SortBy::Number(POINT),
        Direction::Ascending,
    );
    assert_eq!(sorted.text, ".25\n\u{feff}.5\n1");
    for (text, number) in [
        ("\u{200e}.5", "0.5"),
        // How ICU 78 writes numbers in Hebrew, Arabic and Persian.
        ("\u{200e}-1,234.5", "-1234.5"),
        ("\u{61c}-٥", "-5"),
        ("\u{200e}\u{2212}۵", "-5"),
        ("cold \u{2066}-5\u{2069} out", "-5"),
        ("\u{200e}-.5", "-0.5"),
        ("file\u{200e}-5", "5"),
    ] {
        assert_eq!(read(text, POINT), number, "{text:?}");
    }
    assert_eq!(read("\u{feff},5", COMMA), "0,5");
}

#[test]
fn numbers_are_exact() {
    let text = "0.30000000000000004\n0.3\n0.2999999999999999999999999999999999";
    let sorted = sort(text, SortBy::Number(POINT), Direction::Ascending).text;
    assert_eq!(
        sorted,
        "0.2999999999999999999999999999999999\n0.3\n0.30000000000000004"
    );

    let long = "9".repeat(400);
    let text = format!("1{}\n{long}\n-{long}\n-1", "0".repeat(400));
    let sorted = sort(&text, SortBy::Number(POINT), Direction::Ascending).text;
    assert_eq!(sorted, format!("-{long}\n-1\n{long}\n1{}", "0".repeat(400)));
}

#[test]
fn separators_depend_on_the_region() {
    assert_eq!(read("1,234.5 kg", POINT), "1234.5");
    assert_eq!(read("1.234,5 kg", COMMA), "1234,5");
    assert_eq!(read("1,234", COMMA), "1,234");
    assert_eq!(read("1.234", POINT), "1.234");
    assert_eq!(read("1\u{202f}234\u{a0}567,8", SPACE), "1234567,8");
    assert_eq!(read("1 234 kr", SPACE), "1234");
    assert_eq!(read("1\t234", SPACE), "1", "a tab separates cells");
    let apostrophe = Separators {
        decimal: '.',
        group: '’',
    };
    assert_eq!(read("1'234’567.8", apostrophe), "1234567.8");
    assert_eq!(read("12,34,567", POINT), "1234567");
}

#[test]
fn a_separator_that_does_not_fit_ends_the_number() {
    assert_eq!(read("1,2 and 3", POINT), "1");
    assert_eq!(read("1,2345", POINT), "1");
    assert_eq!(read("2024,123", POINT), "2024");
    assert_eq!(read("1,234,5", POINT), "1");
    assert_eq!(read("7, 8", POINT), "7");
    assert_eq!(read("1,234, 5", POINT), "1234");
    assert_eq!(read("3.", POINT), "3");
    assert_eq!(read("1.2.3", POINT), "1.2");
}

#[test]
fn a_number_can_start_with_the_decimal_separator() {
    assert_eq!(read(".5", POINT), "0.5");
    assert_eq!(read("about -.50", POINT), "-0.5");
    for text in [
        "$.50",
        "US$.50",
        "€.50",
        "-$.50",
        "+.50",
        "(.50)",
        "~.5",
        "=.5",
        "p<.5",
        "p>.5",
        "≤.5",
        "x*.5",
        "a/.5",
        "a:.5",
        "<td>.5</td>",
        "\".5\"",
        "“.5”",
        "'-.5'",
        "•.5",
        "·.5",
        "the boys' '.5'",
        "'tis '.5'",
        "the boys’ ‘.5’",
    ] {
        assert_eq!(read(text, POINT), "0.5", "{text}");
    }
    let prices = "$1.50\n$.99\n$12";
    let sorted = sort(prices, SortBy::Number(POINT), Direction::Ascending);
    assert_eq!(sorted.text, "$.99\n$1.50\n$12");
}

#[test]
fn a_number_can_follow_a_bullet() {
    let sorted = sort(
        "•.5 cups\n•1 cup\n•.25 cup",
        SortBy::Number(POINT),
        Direction::Ascending,
    );
    assert_eq!(sorted.text, "•.25 cup\n•.5 cups\n•1 cup");
}

#[test]
fn a_cell_can_start_with_a_decimal_point() {
    let sorted = sort(
        "Anna,.5\nBert,1\nCleo,.25",
        SortBy::Number(POINT),
        Direction::Ascending,
    );
    assert_eq!(sorted.text, "Cleo,.25\nAnna,.5\nBert,1");
    for text in [",.5", "\"Anna\",.5", "Anna,\".5\"", "Anna;.5", "|.5|"] {
        assert_eq!(read(text, POINT), "0.5", "{text}");
    }
}

#[test]
fn a_point_behind_a_word_or_another_point_starts_no_number() {
    for text in [
        "v.5",
        "p.5",
        "...5",
        "…5",
        "..5",
        "(a).5",
        "[b].5",
        "\"a\".5",
        "\"\".5",
        "\"Anna \".5",
        "“a”.5",
        "C#.5",
        "🙂.5",
    ] {
        assert_eq!(read(text, POINT), "5", "{text}");
    }
}

#[test]
fn a_decimal_comma_can_start_a_number() {
    for text in [
        ",5",
        "p < ,5",
        "p<,5",
        "p>,5",
        "€,50",
        "€-,50",
        "+,5",
        "(,5)",
        "(+,5)",
        "x=,5",
        "≈,5",
        "Anna;,5",
        "\"Anna\";\",5\"",
        "„,5“",
        "'+,5'",
        "•,5",
        "·,5",
        "'Anna',',5'",
        "“Anna”,“,5”",
        "”Anna”,”,5”",
        "„Anna“,„,5“",
        "«Anna»,«,5»",
        "»Anna«,»,5«",
        "'Anna's',',5'",
        "\"Anna\",\"Bert\",\",5\"",
        "\"a \"\"b\"\"\",\",5\"",
        "{\"a\":\",5\"}",
        "Anna's ',5'",
    ] {
        assert_eq!(read(text, COMMA), "0,5", "{text}");
    }
    assert_eq!(read("-,5", COMMA), "-0,5");
}

#[test]
fn a_quoted_cell_can_start_with_a_decimal_comma() {
    let sorted = sort(
        "\"Anna\",\"1,2\"\n\"Bert\",\",5\"\n\"Cleo\",\",25\"",
        SortBy::Number(COMMA),
        Direction::Ascending,
    );
    assert_eq!(
        sorted.text,
        "\"Cleo\",\",25\"\n\"Bert\",\",5\"\n\"Anna\",\"1,2\""
    );
}

#[test]
fn a_comma_between_two_cells_is_not_a_decimal_comma() {
    let sorted = sort(
        "\"Anna\",12\n\"Bert\",5\n\"Cleo\",100",
        SortBy::Number(COMMA),
        Direction::Ascending,
    );
    assert_eq!(sorted.text, "\"Bert\",5\n\"Anna\",12\n\"Cleo\",100");
    for cell in [
        "Anna",
        "'Anna'",
        "Anna’",
        "“Anna”",
        "„Anna“",
        "«Anna»",
        "\"\"",
        "\"Anna \"",
        "\"Anna\",\"Bert \"",
        "\"Total:\"",
        "'Total:'",
        "'Anna's total:'",
        "'Hello,'",
        "“Hello,”",
        "„Total:“",
        "« Anna »",
        "\"€\"",
        "'€'",
        "\"-\"",
        "--",
        "<ann@example.com>",
        "<b>Anna</b>",
        "Anna (left)",
        "Anna.",
        "Anna!",
        "Anna?",
        "Anna:",
        "%",
        "C#",
        "C+",
        "C++",
        "A-",
        "**Anna**",
        "_Anna_",
        "https://example.com/",
        "🙂",
    ] {
        assert_eq!(read(&format!("{cell},12"), COMMA), "12", "{cell}");
    }
}

#[test]
fn reads_digits_of_other_scripts() {
    assert_eq!(read("٣٥ تفاح", POINT), "35");
    assert_eq!(read("１２個", POINT), "12");
    assert_eq!(read("m² 7", POINT), "7");
    assert_eq!(read("½", POINT), "");
}

#[test]
fn refuses_a_language_that_is_not_a_code() {
    for language in ["", "en_US", "Swedish language"] {
        let by = SortBy::Alphabet { language };
        assert_eq!(
            sort_lines("a", by, Direction::Ascending, &|| false),
            Err(SortError::UnknownLanguage(language.to_owned()))
        );
    }
}

#[test]
fn stops_when_asked_and_has_limits() {
    let asked = Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        asked.get() == 3
    };
    let by = SortBy::Alphabet { language: "en" };
    let sort = |text: &str| sort_lines(text, by, Direction::Ascending, &stop);
    assert_eq!(sort("a\nb\nc\nd\ne"), Err(SortError::Stopped));
    assert_eq!(asked.get(), 3);
    assert_eq!(sort(&"a".repeat(MAX_BYTES + 1)), Err(SortError::TooLong));
    assert_eq!(sort(&"\n".repeat(MAX_LINES + 1)), Err(SortError::TooLong));
}

#[test]
fn many_stacked_marks_take_no_longer_than_other_text() {
    let marks = "\u{f71}\u{f80}".repeat(20_000);
    let text = format!("b{marks}\na{marks}");
    assert_eq!(alphabet("bo", &text), format!("a{marks}\nb{marks}"));
}

fn any_order() -> impl Strategy<Value = (SortBy<'static>, Direction)> {
    let by = prop::sample::select(vec![
        SortBy::Alphabet { language: "en" },
        SortBy::Alphabet { language: "sv" },
        SortBy::Number(POINT),
        SortBy::Number(SPACE),
        SortBy::Length,
    ]);
    let direction = prop::sample::select(vec![Direction::Ascending, Direction::Descending]);
    (by, direction)
}

proptest! {
    #[test]
    fn keeps_every_line_and_every_line_break(
        text in "([a-cÖé0-9 .,\t-]|\n|\r\n){0,60}",
        (by, direction) in any_order(),
    ) {
        let sorted = sort(&text, by, direction);
        let contents = |text: &str| -> Vec<String> {
            let mut all: Vec<_> = lines(text).map(|line| line.content.to_owned()).collect();
            all.sort();
            all
        };
        let endings = |text: &str| -> Vec<String> {
            lines(text).map(|line| line.ending.to_owned()).collect()
        };
        // An empty line that ends up last has no line break to show that it is there.
        if lines(&text).last().is_none_or(|line| !line.ending.is_empty()) {
            prop_assert_eq!(contents(&sorted.text), contents(&text));
            prop_assert_eq!(endings(&sorted.text), endings(&text));
        }
        prop_assert_eq!(sorted.text.len(), text.len());
        prop_assert_eq!(sort(&sorted.text, by, direction).text, sorted.text);
    }

    #[test]
    fn whole_numbers_sort_as_numbers(numbers in prop::collection::vec(any::<i64>(), 1..30)) {
        let text = numbers.iter().map(i64::to_string).collect::<Vec<_>>().join("\n");
        let mut expected = numbers;
        expected.sort();
        let expected: Vec<_> = expected.iter().map(i64::to_string).collect();
        let sorted = sort(&text, SortBy::Number(POINT), Direction::Ascending);
        prop_assert_eq!(sorted.text, expected.join("\n"));
        prop_assert_eq!(sorted.numbers.into_iter().flatten().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn any_line_can_be_read(text: String, decimal: char, group: char) {
        let separators = Separators { decimal, group };
        let sorted = sort(&text, SortBy::Number(separators), Direction::Ascending);
        prop_assert_eq!(sorted.numbers.len(), lines(&text).count());
    }

    #[test]
    fn sort_keys_agree_with_the_collator(a in "[a-cA-CÖöéß \u{301}-]{0,8}", b in "[a-cA-CÖöéß \u{301}-]{0,8}") {
        for language in ["en", "sv", "de-u-co-phonebk"] {
            let locale = Locale::try_from_str(language).unwrap();
            let collator = Collator::try_new((&locale).into(), CollatorOptions::default()).unwrap();
            let keys = Keys::new(SortBy::Alphabet { language }).unwrap();
            prop_assert_eq!(keys.of(&a).cmp(&keys.of(&b)), collator.compare(&a, &b));
        }
    }
}
