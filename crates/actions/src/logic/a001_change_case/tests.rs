use std::cell::Cell;

use proptest::prelude::*;

use super::*;

fn change(text: &str, style: CaseStyle) -> String {
    change_in("en", text, style)
}

fn change_in(language: &str, text: &str, style: CaseStyle) -> String {
    change_case(text, style, language, &|| false).unwrap().text
}

#[test]
fn changes_the_examples() {
    let text = "HTTPRequest count\nuser_id";
    assert_eq!(
        change(text, CaseStyle::Snake),
        "http_request_count\nuser_id"
    );
    assert_eq!(change(text, CaseStyle::Camel), "httpRequestCount\nuserId");
    assert_eq!(change("straße", CaseStyle::Upper), "STRASSE");
    assert_eq!(
        change("don't panic at the NASA lab", CaseStyle::Title),
        "Don't Panic At The NASA Lab"
    );

    let address = "dont-panic-10-creme-brulee-tips-tricks";
    let title = "  Don’t Panic: 10 Crème Brûlée Tips & Tricks!  ";
    assert_eq!(change(title, CaseStyle::WebAddress), address);
    assert_eq!(change(address, CaseStyle::WebAddress), address);
    assert_eq!(
        change("Save €5 at 25°C™", CaseStyle::WebAddress),
        "save-5-at-25-c"
    );
}

#[test]
fn keeps_line_breaks_and_starts_again_on_each_line() {
    let text = "one two\r\n\r\nthree four\n";
    assert_eq!(
        change(text, CaseStyle::Title),
        "One Two\r\n\r\nThree Four\n"
    );
    assert_eq!(
        change(text, CaseStyle::Sentence),
        "One two\r\n\r\nThree four\n"
    );
    assert_eq!(change(text, CaseStyle::Camel), "oneTwo\r\n\r\nthreeFour\n");
    assert_eq!(
        change(text, CaseStyle::WebAddress),
        "one-two\r\n\r\nthree-four\n"
    );
}

#[test]
fn title_case_keeps_acronyms_unless_the_whole_line_is_capitals() {
    assert_eq!(change("NASA", CaseStyle::Title), "Nasa");
    assert_eq!(
        change("THE NASA LAB\nthe NASA lab", CaseStyle::Title),
        "The Nasa Lab\nThe NASA Lab"
    );
    assert_eq!(change("my iPhone", CaseStyle::Title), "My IPhone");
    // ª is not a lowercase letter, so this line is all capitals.
    assert_eq!(
        change_in("es", "1ª EDICIÓN", CaseStyle::Title),
        "1ª Edición"
    );
}

#[test]
fn title_case_starts_words_only_after_other_characters() {
    assert_eq!(change("rock ’n’ roll", CaseStyle::Title), "Rock ’N’ Roll");
    assert_eq!(
        change("o'brien isn’t in", CaseStyle::Title),
        "O'brien Isn’t In"
    );
    assert_eq!(
        change("well-known (and) 3rd", CaseStyle::Title),
        "Well-Known (And) 3rd"
    );
    assert_eq!(
        change("cre\u{300}me e\u{301}te", CaseStyle::Title),
        "Cre\u{300}me E\u{301}te"
    );
}

#[test]
fn sentence_case_lowers_names_and_acronyms() {
    assert_eq!(
        change(
            "HELLO FROM NASA. IS ANN IN? \"YES!\" (OK)",
            CaseStyle::Sentence
        ),
        "Hello from nasa. Is ann in? \"Yes!\" (Ok)"
    );
    assert_eq!(
        change("version 3.5 is at example.com now", CaseStyle::Sentence),
        "Version 3.5 is at example.com now"
    );
    assert_eq!(
        change("use one, e.g. this. then stop", CaseStyle::Sentence),
        "Use one, e.g. this. Then stop"
    );
    assert_eq!(
        change("open until 5 p.m. We wait", CaseStyle::Sentence),
        "Open until 5 p.m. We wait"
    );
    assert_eq!(
        change("1. first\n  second", CaseStyle::Sentence),
        "1. First\n  Second"
    );
}

#[test]
fn splits_words_at_capitals() {
    let snake = |text| change(text, CaseStyle::Snake);
    assert_eq!(snake("vector4d"), "vector4d");
    assert_eq!(snake("Vector4D"), "vector4_d");
    assert_eq!(snake("sha256Hash"), "sha256_hash");
    assert_eq!(snake("HTTP2Server"), "http2_server");
    assert_eq!(snake("MP3s 3D"), "mp3s_3d");
    assert_eq!(snake("parseURLs"), "parse_urls");
    assert_eq!(snake("userIDs"), "user_ids");
    assert_eq!(snake("AClass"), "a_class");
    assert_eq!(snake("don't stop"), "dont_stop");
    assert_eq!(
        snake("E\u{301}coleE\u{301}te\u{301}"),
        "e\u{301}cole_e\u{301}te\u{301}"
    );
    assert_eq!(snake("  foo.bar(baz)  \n---\nQux"), "foo_bar_baz\n---\nqux");
    assert_eq!(
        change("ÉcoleÉté 10 tips", CaseStyle::Camel),
        "écoleÉté10Tips"
    );
}

#[test]
fn kebab_case_keeps_accents_and_a_web_address_does_not() {
    assert_eq!(change("Crème Brûlée", CaseStyle::Kebab), "crème-brûlée");
    assert_eq!(
        change("Cre\u{300}me Brûlée", CaseStyle::WebAddress),
        "creme-brulee"
    );
}

#[test]
fn a_web_address_has_only_latin_letters_and_digits() {
    let address = |text| change(text, CaseStyle::WebAddress);
    assert_eq!(address("Straße & Œuvre"), "strasse-oeuvre");
    assert_eq!(address("большой день"), "bolshoi-den");
    assert_eq!(address("北京 2026"), "bei-jing-2026");
    assert_eq!(address("10½ m²"), "10-1-2-m2");
    assert_eq!(address("dogs’ rock ’n’ roll"), "dogs-rock-n-roll");
    assert_eq!(
        change_in("tr", "ISPARTA İzmir", CaseStyle::WebAddress),
        "isparta-izmir"
    );
}

#[test]
fn a_web_address_with_nothing_left_is_refused() {
    for text in ["!!!", "", "  \n ", "🎉"] {
        assert_eq!(
            change_case(text, CaseStyle::WebAddress, "en", &|| false),
            Err(ChangeCaseError::NothingLeft)
        );
    }
    assert_eq!(change("a b\n!!!\nc", CaseStyle::WebAddress), "a-b\n\nc");
}

#[test]
fn follows_the_language() {
    assert_eq!(change("ΟΔΟΣ", CaseStyle::Lower), "οδος");
    assert_eq!(change("ΟΔΟΣ ΜΟΥ", CaseStyle::Snake), "οδος_μου");
    assert_eq!(
        change_in("tr", "ISPARTA İzmir", CaseStyle::Lower),
        "ısparta izmir"
    );
    assert_eq!(change_in("az-Latn-AZ", "izmir", CaseStyle::Upper), "İZMİR");
    assert_eq!(change_in("tr", "istanbul", CaseStyle::Title), "İstanbul");
    assert_eq!(change("istanbul", CaseStyle::Upper), "ISTANBUL");
    assert_eq!(change_in("nl", "ijsland", CaseStyle::Title), "IJsland");
    assert_eq!(change_in("el", "Άνθρωπος", CaseStyle::Upper), "ΑΝΘΡΩΠΟΣ");
    assert_eq!(change("STRASSE", CaseStyle::Lower), "strasse");

    assert_eq!(
        change_case("a", CaseStyle::Upper, "en_US", &|| false)
            .unwrap_err()
            .to_string(),
        "“en_US” is not a language code. Use one like en or tr-TR."
    );
}

#[test]
fn says_when_a_text_has_no_letter_case() {
    for style in [CaseStyle::Upper, CaseStyle::Title, CaseStyle::Snake] {
        for text in ["", "我喜欢 读书\n", "10 20", "!!!"] {
            let result = change_case(text, style, "en", &|| false).unwrap();
            assert_eq!(result.text, text);
            assert!(result.note().is_some());
        }
    }
    let result = change_case("读书 a", CaseStyle::Lower, "en", &|| false).unwrap();
    assert_eq!(result.note(), None);
    let result = change_case("10 20", CaseStyle::WebAddress, "en", &|| false).unwrap();
    assert_eq!((result.text.as_str(), result.note()), ("10-20", None));
}

#[test]
fn many_stacked_marks_take_no_longer_than_other_text() {
    let text = "ά".to_owned() + &"\u{301}".repeat(200_000);
    let upper = change_in("el", &text, CaseStyle::Upper);
    assert!(upper.starts_with('Α'));
}

#[test]
fn stops_when_asked_and_has_a_limit() {
    let asked = Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        asked.get() == 2
    };
    assert_eq!(
        change_case("a\nb\nc", CaseStyle::Upper, "en", &stop),
        Err(ChangeCaseError::Stopped)
    );
    assert_eq!(asked.get(), 2);
    assert_eq!(
        change_case(&"a".repeat(MAX_BYTES + 1), CaseStyle::Upper, "en", &stop),
        Err(ChangeCaseError::TooLong)
    );
}

const STYLES: [CaseStyle; 8] = [
    CaseStyle::Upper,
    CaseStyle::Lower,
    CaseStyle::Title,
    CaseStyle::Sentence,
    CaseStyle::Camel,
    CaseStyle::Snake,
    CaseStyle::Kebab,
    CaseStyle::WebAddress,
];

fn many_lines() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[a-zA-Z0-9 _.'’\r\n-]{0,40}",
        "[aAßſıİΣσςǅŉﬁé\u{301}\u{307}数4. \n]{0,30}",
    ]
}

proptest! {
    #[test]
    fn never_changes_the_line_breaks(
        text in many_lines(),
        language in prop::sample::select(vec!["en", "tr", "el", "lt", "nl", "hy"]),
    ) {
        let endings = |text: &str| -> Vec<String> {
            lines(text).map(|line| line.ending.to_owned()).filter(|e| !e.is_empty()).collect()
        };
        for style in STYLES {
            if let Ok(result) = change_case(&text, style, language, &|| false) {
                prop_assert_eq!(endings(&result.text), endings(&text));
            }
        }
    }

    #[test]
    fn a_second_run_changes_nothing(text in many_lines()) {
        for style in [CaseStyle::Upper, CaseStyle::Lower, CaseStyle::Snake, CaseStyle::Kebab] {
            let once = change(&text, style);
            prop_assert_eq!(change(&once, style), once, "{:?}", style);
        }
    }

    #[test]
    fn a_web_address_is_safe_and_stable(text in many_lines()) {
        if let Ok(result) = change_case(&text, CaseStyle::WebAddress, "en", &|| false) {
            for line in lines(&result.text) {
                prop_assert!(line.content.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-')));
                prop_assert!(!line.content.starts_with('-') && !line.content.ends_with('-'));
                prop_assert!(!line.content.contains("--"));
            }
            prop_assert_eq!(change(&result.text, CaseStyle::WebAddress), result.text);
        }
    }

    #[test]
    fn title_and_sentence_case_change_only_the_case(text in "[ -~\n]{0,60}") {
        for style in [CaseStyle::Title, CaseStyle::Sentence] {
            prop_assert!(change(&text, style).eq_ignore_ascii_case(&text));
        }
    }
}
