use proptest::prelude::*;
use regex::Regex;

use super::*;

const NEW_YORK: &str = "America/New_York";
/// The last whole second that can be shown, on 9999-12-30.
const LAST_SECOND: i64 = 253_402_207_200;

// The parts of the examples in RFC 7519, section 3.1, 6.1 and appendix A.1.
const HS256: &str = "eyJ0eXAiOiJKV1QiLA0KICJhbGciOiJIUzI1NiJ9";
const NONE: &str = "eyJhbGciOiJub25lIn0";
const CLAIMS: &str = "eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFt\
                      cGxlLmNvbS9pc19yb290Ijp0cnVlfQ";
const SIGNATURE: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const ENCRYPTED: &str = "eyJhbGciOiJSU0ExXzUiLCJlbmMiOiJBMTI4Q0JDLUhTMjU2In0.
    QR1Owv2ug2WyPBnbQrRARTeEk9kDO2w8qDcjiHnSJflSdv1iNqhWXaKH4MqAkQtM
    oNfABIPJaZm0HaA415sv3aeuBWnD8J-Ui7Ah6cWafs3ZwwFKDFUUsWHSK-IPKxLG
    TkND09XyjORj_CHAgOPJ-Sd8ONQRnJvWn_hXV1BNMHzUjPyYwEsRhDhzjAD26ima
    sOTsgruobpYGoQcXUwFDn7moXPRfDE8-NoQX7N7ZYMmpUDkR-Cx9obNGwJQ3nM52
    YCitxoQVPzjbl7WBuB7AohdBoZOdZ24WlN1lVIeh8v1K4krB8xgKvRU8kgFrEn_a
    1rZgN5TiysnmzTROF869lQ.
    AxY8DCtDaGlsbGljb3RoZQ.
    MKOle7UQrG6nSxTLX6Mqwt0orbHvAKeWnDYvpIAeZ72deHxz3roJDXQyhxx0wKaM
    HDjUEOKIwrtkHthpqEanSBNYHZgmNOV7sln1Eu9g3J8.
    fiK51VwhsxJ-siBMR-YFiA";

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

fn example() -> String {
    format!("{HS256}.{CLAIMS}.{SIGNATURE}")
}

/// A token with the contents given, and a signature that is not real.
fn token(header: &str, contents: impl AsRef<[u8]>) -> String {
    let header = URL_SAFE_NO_PAD.encode(header);
    let contents = URL_SAFE_NO_PAD.encode(contents);
    format!("{header}.{contents}.c2lnbmF0dXJl")
}

fn read(contents: impl AsRef<[u8]>) -> Contents {
    let token = token(r#"{"alg":"HS256"}"#, contents);
    decode(&token, at(1_798_034_400), NEW_YORK)
        .unwrap()
        .contents
}

fn pairs(fields: &[Field]) -> Vec<(&str, &str)> {
    fields
        .iter()
        .map(|field| (field.name.as_str(), field.value.as_str()))
        .collect()
}

fn claims(contents: &Contents) -> (Vec<(&str, &str)>, Expiration, &[ClaimDate]) {
    match contents {
        Contents::Claims {
            claims,
            expiration,
            dates,
        } => (pairs(claims), *expiration, dates),
        other => panic!("{other:?}"),
    }
}

/// The exact test of the specification, on the day it was written.
#[test]
fn shows_the_example_of_rfc_7519() {
    let decoded = decode(&example(), at(1_798_034_400), NEW_YORK).unwrap();
    assert_eq!(pairs(&decoded.header), [("typ", "JWT"), ("alg", "HS256")]);
    assert_eq!(decoded.signature.to_string(), "Signature not checked");
    assert!(decoded.removed.is_empty());
    assert!(decoded.repeated.is_empty());
    let (claims, expiration, dates) = claims(&decoded.contents);
    assert_eq!(
        claims,
        [
            ("iss", "joe"),
            ("exp", "1300819380"),
            ("http://example.com/is_root", "true"),
        ]
    );
    assert_eq!(expiration.to_string(), "Expired");
    assert_eq!(
        expiration.note(),
        Some("This depends on the clock of this computer.")
    );
    assert_eq!(dates.len(), 1);
    assert_eq!(dates[0].claim.to_string(), "Expires");
    assert_eq!(
        dates[0].reading.to_string(),
        "2011-03-22 14:43:00 (UTC-04:00), 2011-03-22 18:43:00 UTC"
    );
    assert_eq!(decoded.contents.note(), None);
}

/// Also the exact test of the specification.
#[test]
fn shows_only_the_header_of_an_encrypted_token() {
    let decoded = decode(ENCRYPTED, at(1_798_034_400), NEW_YORK).unwrap();
    assert_eq!(
        pairs(&decoded.header),
        [("alg", "RSA1_5"), ("enc", "A128CBC-HS256")]
    );
    assert_eq!(decoded.contents, Contents::Encrypted);
    assert_eq!(decoded.contents.note(), Some("Contents are encrypted"));

    let three_parts = token(r#"{"alg":"dir","enc":"A256GCM"}"#, "{}");
    let decoded = decode(&three_parts, at(0), "UTC").unwrap();
    assert_eq!(decoded.contents, Contents::Encrypted);
}

/// RFC 7516, section 4.1.2: the header of an encrypted token always has `enc`.
#[test]
fn five_parts_without_enc_are_not_an_encrypted_token() {
    let error = |input: &str| decode(input, at(0), "UTC").unwrap_err();
    for input in [
        format!("{}. Do not share it.", example()),
        format!("{HS256}.{}...", &CLAIMS[..11]),
        format!("{HS256}...."),
        format!("{0},{0}", example()),
        // Two tokens that were wrapped, so that no line holds a whole one.
        format!("{HS256}.\n{CLAIMS}.\n{SIGNATURE}\n{HS256}.\n{CLAIMS}.\n{SIGNATURE}"),
    ] {
        assert_eq!(error(&input), JwtError::NotEncrypted, "{input}");
    }
    assert_eq!(
        JwtError::NotEncrypted.to_string(),
        "This has 5 parts like an encrypted token, but its header names no encryption. \
         It was cut short or has other text attached. Copy the whole token and nothing else."
    );
}

#[test]
fn says_when_several_tokens_were_pasted() {
    let error = |input: &str| decode(input, at(0), "UTC").unwrap_err();
    let token = example();
    let unsigned = format!("{NONE}.{CLAIMS}.");
    for input in [
        format!("{token}\n{token}"),
        format!("{token}\r\n\r\n{unsigned}\r\n"),
        format!("{unsigned} {token}"),
        format!("Bearer {token}\nBearer {token}"),
        format!("[\"{token}\", \"{unsigned}\"]"),
        format!("Use {token} or {token}."),
        format!("{token} {token} {token}"),
        format!("{}\n{token}", ENCRYPTED.replace(char::is_whitespace, "")),
    ] {
        assert_eq!(error(&input), JwtError::SeveralTokens, "{input}");
    }
    assert_eq!(
        JwtError::SeveralTokens.to_string(),
        "This holds more than one token. Paste one at a time."
    );
}

#[test]
fn one_token_can_be_wrapped_anywhere() {
    let encrypted = ENCRYPTED.replace(char::is_whitespace, "");
    for token in [example(), encrypted] {
        for width in 1..token.len() {
            let lines: Vec<&str> = token
                .as_bytes()
                .chunks(width)
                .map(|line| str::from_utf8(line).unwrap())
                .collect();
            let decoded = decode(&lines.join("\n"), at(0), "UTC").unwrap();
            assert_eq!(decoded.removed, [Removed::LineBreaks]);
            let whole = decode(&token, at(0), "UTC").unwrap();
            assert_eq!(decoded.contents, whole.contents);
        }
    }
}

/// RFC 7519, section 6.1.
#[test]
fn shows_that_a_token_has_no_signature() {
    let decoded = decode(&format!("{NONE}.{CLAIMS}."), at(0), "UTC").unwrap();
    assert_eq!(decoded.signature, Signature::None);
    assert_eq!(
        decoded.signature.to_string(),
        "No signature, so anyone could have written this token"
    );
    for (header, signature) in [
        (r#"{"alg":"NonE"}"#, Signature::None),
        (r#"{"\u0061lg":"n\u006fne"}"#, Signature::None),
        (r#"{"alg":"HS256","alg":"none"}"#, Signature::None),
        (r#"{"typ":"none"}"#, Signature::NotChecked),
        (r#"{"alg":["none"]}"#, Signature::NotChecked),
        ("{}", Signature::NotChecked),
    ] {
        let decoded = decode(&token(header, "{}"), at(0), "UTC").unwrap();
        assert_eq!(decoded.signature, signature, "{header}");
    }
}

#[test]
fn a_token_expires_at_exp_and_not_a_moment_earlier() {
    let expiration = |now| {
        let decoded = decode(&example(), now, "UTC").unwrap();
        claims(&decoded.contents).1.to_string()
    };
    assert_eq!(expiration(at(1_300_819_379)), "Not expired yet");
    assert_eq!(
        expiration(Timestamp::from_nanosecond(1_300_819_379_999_999_999).unwrap()),
        "Not expired yet"
    );
    assert_eq!(expiration(at(1_300_819_380)), "Expired");
    assert_eq!(expiration(at(1_300_819_381)), "Expired");
}

#[test]
fn says_when_no_expiration_is_set() {
    for contents in ["{}", r#"{"iat":1}"#, r#"{"EXP":1}"#, r#"{"a":{"exp":1}}"#] {
        let contents = read(contents);
        let (_, expiration, _) = claims(&contents);
        assert_eq!(expiration.to_string(), "No expiration set");
    }
}

#[test]
fn reads_dates_as_seconds_and_flags_milliseconds() {
    for (written, shown, expiration) in [
        (
            "1798034400",
            "2026-12-23 09:00:00 (UTC-05:00), 2026-12-23 14:00:00 UTC",
            "Expired",
        ),
        (
            "1798034400.5",
            "2026-12-23 09:00:00.5 (UTC-05:00), 2026-12-23 14:00:00.5 UTC",
            "Not expired yet",
        ),
        (
            "1.7980344e9",
            "2026-12-23 09:00:00 (UTC-05:00), 2026-12-23 14:00:00 UTC",
            "Expired",
        ),
        (
            "0",
            "1969-12-31 19:00:00 (UTC-05:00), 1970-01-01 00:00:00 UTC",
            "Expired",
        ),
        (
            "1798034400000",
            "Probably milliseconds, but a JWT counts seconds. As milliseconds it is \
             2026-12-23 09:00:00 (UTC-05:00), 2026-12-23 14:00:00 UTC",
            "Expiration not clear",
        ),
        (
            "1798034400000.0",
            "Probably milliseconds, but a JWT counts seconds. As milliseconds it is \
             2026-12-23 09:00:00 (UTC-05:00), 2026-12-23 14:00:00 UTC",
            "Expiration not clear",
        ),
        (
            "-1798034400000",
            "Probably milliseconds, but a JWT counts seconds. As milliseconds it is \
             1913-01-09 05:00:00 (UTC-05:00), 1913-01-09 10:00:00 UTC",
            "Expiration not clear",
        ),
        // The last second with a date, and the next one.
        (
            "253402207200",
            "9999-12-30 17:00:00 (UTC-05:00), 9999-12-30 22:00:00 UTC",
            "Not expired yet",
        ),
        (
            "253402207201",
            "Too far away to show as a date",
            "Not expired yet",
        ),
        // The end of year 9999, which often stands for never.
        (
            "253402300799",
            "Too far away to show as a date",
            "Not expired yet",
        ),
        (
            "1798034400000000",
            "Too far away to show as a date",
            "Not expired yet",
        ),
        (
            "9223372036854775807",
            "Too far away to show as a date",
            "Not expired yet",
        ),
        ("1E400", "Too far away to show as a date", "Not expired yet"),
        ("-377705023202", "Too far away to show as a date", "Expired"),
        (
            "-99999999999999",
            "Too far away to show as a date",
            "Expired",
        ),
        ("-1E400", "Too far away to show as a date", "Expired"),
        (
            "\"1798034400\"",
            "Not a number, so not a date",
            "Expiration not clear",
        ),
        (
            "null",
            "Not a number, so not a date",
            "Expiration not clear",
        ),
    ] {
        let contents = read(format!(
            r#"{{"nbf":{written},"iat":{written},"exp":{written}}}"#
        ));
        let (_, found, dates) = claims(&contents);
        assert_eq!(found.to_string(), expiration, "{written}");
        let names: Vec<String> = dates.iter().map(|date| date.claim.to_string()).collect();
        assert_eq!(names, ["Not before", "Issued", "Expires"]);
        for date in dates {
            assert_eq!(date.reading.to_string(), shown, "{written}");
        }
    }
}

#[test]
fn a_repeated_claim_is_named_and_every_value_is_listed() {
    let contents = r#"{"exp":1,"role":"user","\u0065xp":9000000000,"role":"admin","exp":3}"#;
    let token = token(r#"{"alg":"HS256","typ":"JWT","alg":"RS256"}"#, contents);
    let decoded = decode(&token, at(1_798_034_400), "UTC").unwrap();
    let warnings: Vec<String> = decoded.repeated.iter().map(Repeated::to_string).collect();
    assert_eq!(
        warnings,
        [
            "The header has \"alg\" 2 times. Apps can refuse this token or use only the last value.",
            "The claims have \"exp\" 3 times. Apps can refuse this token or use only the last value.",
            "The claims have \"role\" 2 times. Apps can refuse this token or use only the last value.",
        ]
    );
    assert_eq!(
        pairs(&decoded.header),
        [("alg", "HS256"), ("typ", "JWT"), ("alg", "RS256")]
    );
    let (claims, expiration, dates) = claims(&decoded.contents);
    assert_eq!(
        claims,
        [
            ("exp", "1"),
            ("role", "user"),
            ("exp", "9000000000"),
            ("role", "admin"),
            ("exp", "3"),
        ]
    );
    assert_eq!(expiration, Expiration::Repeated);
    assert_eq!(dates.len(), 3);
}

#[test]
fn contents_that_are_not_claims_are_shown_with_a_note() {
    for (contents, kind, note) in [
        (
            example(),
            TextKind::Token,
            "The contents are another token. Decode them on their own",
        ),
        (
            format!("\"{}\"", example()),
            TextKind::Token,
            "The contents are another token. Decode them on their own",
        ),
        (
            "[1, 2]".to_owned(),
            TextKind::OtherJson,
            "The contents are JSON, but not a list of claims",
        ),
        (
            "Hello, world.\r\nHow are you?".to_owned(),
            TextKind::Plain,
            "The contents are text, not claims",
        ),
        (
            "{\"exp\":1".to_owned(),
            TextKind::Plain,
            "The contents are text, not claims",
        ),
        (
            format!("{0}\n{0}", example()),
            TextKind::Plain,
            "The contents are text, not claims",
        ),
        (
            "a.b.c".to_owned(),
            TextKind::Plain,
            "The contents are text, not claims",
        ),
    ] {
        let found = read(&contents);
        assert_eq!(found.note(), Some(note), "{contents}");
        assert_eq!(
            found,
            Contents::Text {
                text: Private(contents),
                kind
            }
        );
    }
    for (contents, size, first) in [
        (&[0xFF, 0xEF][..], 2, "FF EF"),
        (b"a\0b", 3, "61 00 62"),
        (
            &[0x80; 40],
            40,
            "80 80 80 80 80 80 80 80 80 80 80 80 80 80 80 80",
        ),
    ] {
        let found = read(contents);
        assert_eq!(found.note(), Some("The contents are not text"));
        assert_eq!(
            found,
            Contents::NotText {
                size,
                first_bytes: Private(first.to_owned())
            }
        );
    }
}

#[test]
fn values_stay_as_they_were_written() {
    let contents = read(
        r#" { "big" : 12345678901234567890123 , "rate":1.10, "x\"y,:}":"a\\\"b,:{", "list":[1, {"a":"]"}],
            "none":null, "emoji":"\ud83d\ude00", "half":"\uDEAD", "":"" } "#,
    );
    assert_eq!(
        claims(&contents).0,
        [
            ("big", "12345678901234567890123"),
            ("rate", "1.10"),
            ("x\"y,:}", "a\\\"b,:{"),
            ("list", r#"[1, {"a":"]"}]"#),
            ("none", "null"),
            ("emoji", "\u{1F600}"),
            ("half", r#""\uDEAD""#),
            ("", ""),
        ]
    );
}

#[test]
fn a_token_cannot_hide_what_it_holds() {
    let token = token(
        r#"{"alg":"HS256","\u200bkid":"1","\u200bkid":"2"}"#,
        "{\"sub\":\"user\u{202E}nimda\",\"n\":\"a\\nrole: admin\\u0000\\u001b[31m\",\
         \"\u{200B}exp\":1,\"list\":[1,\r\n\t\"\u{2067}x\"],\"name\":\"Zo\u{EB} \u{5D0} \u{1F600}\"}",
    );
    let decoded = decode(&token, at(0), "UTC").unwrap();
    let Contents::Claims { claims, .. } = &decoded.contents else {
        panic!("{decoded:?}");
    };
    let shown: Vec<(String, String)> = claims
        .iter()
        .map(|field| (field.shown_name(), field.value.shown()))
        .collect();
    let expected = [
        ("sub", "user<U+202E>nimda"),
        ("n", "a<U+000A>role: admin<U+0000><U+001B>[31m"),
        ("<U+200B>exp", "1"),
        ("list", "[1,   \"<U+2067>x\"]"),
        ("name", "Zo\u{EB} \u{5D0} \u{1F600}"),
    ];
    assert_eq!(
        shown,
        expected.map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
    // Copy still gets the exact text.
    assert_eq!(claims[0].value.as_str(), "user\u{202E}nimda");
    assert!(
        decoded.repeated[0]
            .to_string()
            .starts_with("The header has \"<U+200B>kid\" 2 times.")
    );

    let Contents::Text { text, .. } = read("one\r\n\ttwo\u{202E}") else {
        panic!("not text");
    };
    assert_eq!(text.shown(), "one\r\n\ttwo<U+202E>");
    assert_eq!(text.as_str(), "one\r\n\ttwo\u{202E}");
}

#[test]
fn invisible_characters_are_the_ones_unicode_lists() {
    let listed =
        r"[\p{White_Space}\p{Cc}\p{Default_Ignorable_Code_Point}\x{2800}\x{FFF9}-\x{FFFB}]";
    let every: String = (char::MIN..=char::MAX).collect();
    let listed: Vec<char> = Regex::new(listed)
        .unwrap()
        .find_iter(&every)
        .filter_map(|found| found.as_str().chars().next())
        .collect();
    let found: Vec<char> = every.chars().filter(|&c| is_invisible(c)).collect();
    assert_eq!(found, listed);
}

#[test]
fn removes_and_mentions_what_was_copied_along() {
    use Removed::{Bearer, LineBreaks, Quotes, Spaces};
    let token = example();
    let (left, right) = token.split_at(50);
    for (input, removed) in [
        (token.clone(), &[][..]),
        (format!("Bearer {token}"), &[Bearer]),
        (format!("BEARER  {token}"), &[Bearer, Spaces]),
        (format!("bearer\t{token}\n"), &[Bearer, LineBreaks]),
        (format!("\"{token}\""), &[Quotes]),
        (format!("\u{201C}{token}\u{201D}"), &[Quotes]),
        (format!(" 'Bearer {token}' "), &[Bearer, Spaces, Quotes]),
        (format!("Bearer \"{token}\""), &[Bearer, Quotes]),
        (format!("{left}\r\n  {right}"), &[LineBreaks, Spaces]),
        (format!("\u{A0}{token}"), &[Spaces]),
    ] {
        let decoded = decode(&input, at(0), "UTC").unwrap();
        assert_eq!(decoded.removed, removed, "{input:?}");
        assert_eq!(decoded.header.len(), 2);
    }
    assert_eq!(Bearer.to_string(), "Removed the word Bearer");
}

#[test]
fn refuses_what_is_not_a_token() {
    let bad = |part, character| JwtError::BadCharacter { part, character };
    for (input, expected) in [
        (String::new(), JwtError::Empty),
        (" \n\"\"".to_owned(), JwtError::Empty),
        ("Bearer ".to_owned(), JwtError::Empty),
        ("hello".to_owned(), JwtError::WrongNumberOfParts(1)),
        (format!("{HS256}.{CLAIMS}"), JwtError::WrongNumberOfParts(2)),
        (format!("{HS256}.a.b.c"), JwtError::WrongNumberOfParts(4)),
        ("a.b.c.d.e.f".to_owned(), JwtError::WrongNumberOfParts(6)),
        ("..".to_owned(), JwtError::NoHeader),
        (
            format!("{CLAIMS}x.{CLAIMS}."),
            JwtError::Damaged(Part::Header),
        ),
        (format!("W10.{CLAIMS}."), JwtError::NoHeader),
        (format!("_-8.{CLAIMS}."), JwtError::NoHeader),
        (format!("{HS256}=.{CLAIMS}."), bad(Part::Header, '=')),
        (format!("{HS256}.{CLAIMS}+."), bad(Part::Contents, '+')),
        (
            format!("{HS256}.\u{200B}{CLAIMS}."),
            bad(Part::Contents, '\u{200B}'),
        ),
        (
            format!("{HS256}.{}.", &CLAIMS[..5]),
            JwtError::Damaged(Part::Contents),
        ),
        ("a".repeat(MAX_LENGTH + 1), JwtError::TooLong),
    ] {
        assert_eq!(decode(&input, at(0), "UTC"), Err(expected), "{:.80}", input);
    }
    assert_eq!(
        decode(&example(), at(0), "Mars/Olympus_Mons"),
        Err(JwtError::UnknownZone("Mars/Olympus_Mons".to_owned()))
    );
}

#[test]
fn names_the_character_that_does_not_belong() {
    for (character, named) in [
        ('=', "the character ="),
        ('\u{200B}', "the invisible character U+200B"),
        ('\u{0}', "the invisible character U+0000"),
        ('\u{3164}', "the invisible character U+3164"),
        ('\u{2013}', "the character \u{2013} (U+2013)"),
        ('\u{20AC}', "the character \u{20AC} (U+20AC)"),
        ('\u{2022}', "the character \u{2022} (U+2022)"),
        ('\u{1F600}', "the character \u{1F600} (U+1F600)"),
        ('\u{435}', "the character \u{435} (U+0435)"),
    ] {
        let error = |input: String| decode(&input, at(0), "UTC").unwrap_err().to_string();
        assert_eq!(
            error(format!("{HS256}{character}.{CLAIMS}.")),
            format!("The first part has {named}, which a JWT never uses. Copy the token again.")
        );
        assert_eq!(
            error(format!("{HS256}.{CLAIMS}{character}.")),
            format!("The second part has {named}, which a JWT never uses. Copy the token again.")
        );
    }
}

#[test]
fn says_when_a_token_was_shortened() {
    for (input, part) in [
        (format!("{}\u{2026}.{CLAIMS}.", &HS256[..9]), Part::Header),
        (format!("{HS256}.{}\u{2026}.", &CLAIMS[..9]), Part::Contents),
    ] {
        assert_eq!(decode(&input, at(0), "UTC"), Err(JwtError::Shortened(part)));
    }
    assert_eq!(
        JwtError::Shortened(Part::Header).to_string(),
        "The first part was shortened with the character \u{2026}, so some of it is missing. \
         Copy the whole token again."
    );
}

/// The word would sound as if the signature had been checked.
#[test]
fn never_says_valid() {
    let source = include_str!("../a014_decode_a_jwt.rs");
    assert!(!source.to_lowercase().contains("valid"));
}

#[test]
fn debug_output_leaves_out_what_the_token_holds() {
    for contents in [r#"{"sub":"secret-name"}"#, "secret-name", "secret-name\0"] {
        let token = token(r#"{"alg":"HS256","kid":"secret-key"}"#, contents);
        let shown = format!("{:?}", decode(&token, at(0), "UTC").unwrap());
        assert!(!shown.contains("secret"), "{shown}");
        assert!(!shown.contains("73 65"), "{shown}");
    }
}

/// The limit is what makes this quick, because every step reads the token once.
#[test]
fn handles_the_longest_token() {
    let deep = "[".repeat(700_000);
    assert!(matches!(read(&deep), Contents::Text { .. }));
    let deep = format!("{{\"a\":{}{}}}", "[".repeat(300_000), "]".repeat(300_000));
    assert_eq!(claims(&read(&deep)).0.len(), 1);
    let many = vec!["\"a\":1"; 120_000].join(",");
    assert_eq!(claims(&read(format!("{{{many}}}"))).0.len(), 120_000);
}

proptest! {
    #[test]
    fn shows_every_name_and_value(
        members in prop::collection::vec((".*", any_json()), 0..8),
        spaces in "[ \t\r\n]{0,3}",
    ) {
        let text: Vec<String> = members
            .iter()
            .map(|(name, value)| {
                let name = serde_json::to_string(name).unwrap();
                format!("{spaces}{name}{spaces}:{spaces}{value}{spaces}")
            })
            .collect();
        let contents = read(format!("{{{}}}", text.join(",")));
        let (found, _, _) = claims(&contents);
        prop_assert_eq!(found.len(), members.len());
        for ((name, value), (found_name, found_value)) in members.iter().zip(found) {
            prop_assert_eq!(name, found_name);
            match value {
                serde_json::Value::String(text) => prop_assert_eq!(text, found_value),
                other => prop_assert_eq!(other.to_string(), found_value),
            }
        }
    }

    /// Also where there is no date to show. Only 13 digits give no verdict.
    #[test]
    fn is_expired_from_exp_on(
        exp in prop_oneof![
            any::<i64>(),
            -999_999_999_999_i64..=999_999_999_999,
            LAST_SECOND - 5..=LAST_SECOND + 5,
        ],
        now in 0..=LAST_SECOND,
    ) {
        let token = token("{}", format!(r#"{{"exp":{exp}}}"#));
        let decoded = decode(&token, at(now), "UTC").unwrap();
        let expected = if (1_000_000_000_000..=9_999_999_999_999).contains(&exp.unsigned_abs()) {
            Expiration::Unclear
        } else if now >= exp {
            Expiration::Expired
        } else {
            Expiration::NotExpired
        };
        prop_assert_eq!(claims(&decoded.contents).1, expected);
    }

    #[test]
    fn what_is_shown_has_nothing_invisible_but_spaces(text in ".*") {
        let shown = with_codes(&text, &[]);
        prop_assert!(!shown.contains(|c| c != ' ' && is_invisible(c)), "{:?}", shown);
        if !text.contains(is_invisible) {
            prop_assert_eq!(shown, text);
        }
    }

    #[test]
    fn never_panics(input in ".*") {
        let _ = decode(&input, at(0), "UTC");
    }

    #[test]
    fn never_panics_on_something_like_a_token(
        header in prop::collection::vec(any::<u8>(), 0..40),
        contents in prop::collection::vec(any::<u8>(), 0..40),
        cut in 0_usize..60,
    ) {
        let _ = read(&contents);
        let header = URL_SAFE_NO_PAD.encode(header);
        let _ = decode(&format!("{header}..{header}"), at(0), "UTC");
        let whole = example();
        let _ = decode(&whole[..cut], at(0), "UTC");
        let _ = decode(&whole[cut..], at(0), "UTC");
    }
}

fn any_json() -> impl Strategy<Value = serde_json::Value> {
    let leaf = prop_oneof![
        Just(serde_json::Value::Null),
        any::<bool>().prop_map(Into::into),
        any::<i64>().prop_map(Into::into),
        ".*".prop_map(Into::into),
    ];
    leaf.prop_recursive(3, 16, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Into::into),
            prop::collection::btree_map(".*", inner, 0..4)
                .prop_map(|map| serde_json::Value::Object(map.into_iter().collect())),
        ]
    })
}
