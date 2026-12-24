use proptest::prelude::*;

use super::*;

fn formats(text: &str) -> ColorFormats {
    convert_color(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn hex(text: &str) -> String {
    formats(text).hex
}

fn error(text: &str) -> ColorError {
    match convert_color(text) {
        Ok(formats) => panic!("{text} was read as {}", formats.hex),
        Err(error) => error,
    }
}

#[test]
fn the_example_in_the_spec() {
    let blue = formats("#3B82F6");
    assert_eq!(
        blue,
        ColorFormats {
            hex: "#3B82F6".to_owned(),
            rgb: "rgb(59 130 246)".to_owned(),
            hsl: "hsl(217.2 91.2% 59.8%)".to_owned(),
            oklch: "oklch(0.62308 0.18801 259.815)".to_owned(),
            notes: vec![],
        }
    );
    assert_eq!(formats(&blue.hsl).hex, "#3B82F6");
    assert_eq!(formats(&blue.oklch).hex, "#3B82F6");

    let half = formats("#3B82F680");
    assert_eq!(half.rgb, "rgb(59 130 246 / 50%)");
    assert_eq!(half.hsl, "hsl(217.2 91.2% 59.8% / 50%)");
    assert_eq!(half.oklch, "oklch(0.62308 0.18801 259.815 / 50%)");
    assert_eq!(half.notes, [ColorNote::TransparencyLast]);

    let wide = formats("oklch(0.7 0.3 150)");
    assert_eq!(wide.hex, "#00BE58");
    assert_eq!(wide.rgb, "rgb(0 190 88)");
    assert_eq!(wide.oklch, "oklch(0.7 0.3 150)");
    assert_eq!(wide.notes, [ColorNote::OutsideSrgb(CloseMatch::LessChroma)]);
}

#[test]
fn values_picked_from_the_screen_use_the_same_text() {
    let picked = Color::from_rgba8([0x33, 0x66, 0xCC, 255]).formats();
    assert_eq!(picked.hex, "#3366CC");
    assert_eq!(picked.rgb, "rgb(51 102 204)");
    assert_eq!(picked.hsl, "hsl(220 60% 50%)");
}

#[test]
fn hex_has_four_lengths_and_an_optional_sign() {
    for (text, expected) in [
        ("#123", "#112233"),
        ("123", "#112233"),
        ("#1234", "#11223344"),
        ("#a1b2c3", "#A1B2C3"),
        ("a1B2c3", "#A1B2C3"),
        ("#a1b2c3d4", "#A1B2C3D4"),
        ("#a1b2c3ff", "#A1B2C3"),
        ("  #fff\n", "#FFFFFF"),
    ] {
        assert_eq!(hex(text), expected, "{text}");
    }
    assert_eq!(formats("#a1b2c3ff").notes, [ColorNote::TransparencyLast]);
    assert_eq!(formats("#abc").notes, []);
    assert_eq!(error("#12345"), ColorError::HexLength { digits: 5 });
    assert_eq!(error("1234567"), ColorError::HexLength { digits: 7 });
    assert_eq!(error("#"), ColorError::HexLength { digits: 0 });
    assert_eq!(error("#12G"), ColorError::HexDigit { position: 4 });
    assert_eq!(error(" #é00"), ColorError::HexDigit { position: 3 });
}

#[test]
fn hidden_characters_around_a_color_are_ignored() {
    for text in [
        "\u{feff}#123",
        "\u{200e}112233\u{200b}",
        "\u{2068}rgb(17 34 51)\u{2069}\n",
    ] {
        assert_eq!(hex(text), "#112233", "{text:?}");
    }
    assert_eq!(error("\u{feff}"), ColorError::Empty);
    assert_eq!(error("\u{feff}#12g"), ColorError::HexDigit { position: 5 });
    assert_eq!(error("#1\u{200b}23"), ColorError::HexDigit { position: 3 });
}

#[test]
fn both_ways_of_writing_a_function() {
    for text in [
        "rgb(59 130 246 / 50%)",
        "rgb(59 130 246/.5)",
        "RGBA(59, 130, 246, 0.5)",
        "rgba( 59 , 130 , 246 , 50% )",
        "rgb(23.137255% 50.980392% 96.470588% / 5e-1)",
        "rgb(23.137255%, 50.980392%, 96.470588%, 50%)",
        "rgb(59 50.980392% 246 / 50%)",
        "rgb(+59\t130\n246 / 50%)",
        "hsl(217.2 91.2% 59.8% / 50%)",
        "hsl(217.2deg 91.2 59.8 / 50%)",
        "hsla(217.2, 91.2%, 59.8%, 0.5)",
        "oklch(62.308% 47.0025% 259.815deg / 50%)",
        "oklch(0.62308 0.18801 -100.185 / 50%)",
    ] {
        assert_eq!(hex(text), "#3B82F680", "{text}");
    }
}

#[test]
fn hues_wrap_and_take_every_unit() {
    let ten = formats("hsl(10 50% 50%)");
    for hue in ["370", "-350", "10deg", "3610", "0.1745329252rad"] {
        assert_eq!(formats(&format!("hsl({hue} 50% 50%)")), ten, "{hue}");
    }
    assert_eq!(formats("hsl(100grad 50% 50%)"), formats("hsl(90 50% 50%)"));
    assert_eq!(formats("hsl(.25TURN 50% 50%)"), formats("hsl(90 50% 50%)"));
    assert_eq!(formats("hsl(359.97 50% 50%)").hsl, "hsl(0 50% 50%)");
    assert_eq!(formats("oklch(0.6 0.1 359.9997)").oklch, "oklch(0.6 0.1 0)");
}

#[test]
fn grays_have_no_hue() {
    assert_eq!(formats("#808080").hsl, "hsl(none 0% 50.2%)");
    assert_eq!(formats("#808080").oklch, "oklch(0.59987 0 none)");
    assert_eq!(formats("black").oklch, "oklch(0 0 none)");
    assert_eq!(formats("white").oklch, "oklch(1 0 none)");
    assert_eq!(formats("hsl(200 0% 40%)").hsl, "hsl(none 0% 40%)");
    assert_eq!(formats("oklch(0.5 0 200)").oklch, "oklch(0.5 0 none)");
    for level in 0..=255 {
        let gray = Color::from_rgba8([level, level, level, 255]).formats();
        assert!(gray.hsl.starts_with("hsl(none 0% "), "{}", gray.hsl);
        assert!(gray.oklch.ends_with(" 0 none)"), "{}", gray.oklch);
        for form in [&gray.hsl, &gray.oklch] {
            assert_eq!(formats(form).hex, gray.hex, "{form}");
            assert_eq!(formats(form).hsl, gray.hsl, "{form}");
        }
    }
    for level in 0..=1000 {
        let gray = formats(&format!("oklch({} 0 0)", f64::from(level) / 1000.0));
        assert!(
            gray.hsl.starts_with("hsl(none 0% "),
            "{level}: {}",
            gray.hsl
        );
    }
}

/// Close to white and black, the hue and saturation of HSL would come from
/// what rounding left over.
#[test]
fn white_and_black_are_exact_in_every_format() {
    let white = ("#FFFFFF", "hsl(none 0% 100%)");
    let black = ("#000000", "hsl(none 0% 0%)");
    for (text, (hex, hsl)) in [
        ("oklch(1 0 0)", white),
        ("oklch(100% 0 none)", white),
        ("oklch(1.5 0 0)", white),
        ("oklch(1 0.0001 90)", white),
        ("oklch(1 0.0012 105.6)", white),
        ("oklch(1 0.2 90)", white),
        ("oklch(0.9999 0.0001 90)", white),
        ("hsl(60 100% 99.96%)", white),
        ("oklch(0 0.001 90)", black),
        ("oklch(0 0.044722 229.8)", black),
        ("oklch(0 0.06 333)", black),
        ("oklch(0 0.2 90)", black),
        ("oklch(0.001 0.0001 90)", black),
    ] {
        let formats = formats(text);
        assert_eq!(
            (formats.hex.as_str(), formats.hsl.as_str()),
            (hex, hsl),
            "{text}"
        );
    }
    assert_eq!(formats("oklch(1 0 0 / 50%)").hsl, "hsl(none 0% 100% / 50%)");
    assert_eq!(formats("#000001").hsl, "hsl(240 100% 0.2%)");
}

/// OKLCH would show numbers that are too large to read again.
#[test]
fn hsl_stops_before_its_oklch_text_is_too_large() {
    assert_eq!(
        error("hsl(.0 700000 700000 / 0)"),
        ColorError::TooLarge { position: 8 }
    );
    for hue in 0..360 {
        for lightness in [10_000, -10_000] {
            let shown = formats(&format!("hsl({hue} 10000 {lightness})"));
            assert_eq!(formats(&shown.oklch).hex, shown.hex);
        }
    }
}

/// The first three are what Chromium 159 computes too.
#[test]
fn halves_are_rounded_up() {
    for (text, expected) in [
        ("hsl(0 75% 60%)", "#E64D4D"),
        ("hsl(0 100% 95%)", "#FFE6E6"),
        ("rgb(238.5 16.5 238)", "#EF11EE"),
        ("rgb(0 0 0 / 50%)", "#00000080"),
        ("rgb(10% 30% 70%)", "#1A4DB3"),
    ] {
        assert_eq!(hex(text), expected, "{text}");
    }
}

#[test]
fn missing_values_count_as_zero() {
    assert_eq!(hex("rgb(none 130 246)"), "#0082F6");
    assert_eq!(hex("hsl(none 100% 50%)"), "#FF0000");
    assert_eq!(hex("oklch(0.5 none 30)"), hex("oklch(0.5 0 0)"));
    assert_eq!(hex("rgb(1 2 3 / none)"), "#01020300");
    assert_eq!(
        error("rgb(none, 1, 2)"),
        ColorError::WrongKind {
            function: Function::Rgb,
            position: 5
        }
    );
    assert_eq!(
        error("hsl(10, 1%, 2%, none)"),
        ColorError::WrongKind {
            function: Function::Hsl,
            position: 17
        }
    );
}

#[test]
fn values_past_a_css_limit_are_never_moved_silently() {
    for (text, expected) in [
        ("rgb(300 -5 0)", "#FF0000"),
        ("rgb(1 2 3 / 150%)", "#010203"),
        ("hsl(120 -20% 50%)", "#808080"),
        ("oklch(1.5 0 0)", "#FFFFFF"),
        ("oklch(-1 0 0)", "#000000"),
        ("oklch(0.5 -0.1 0)", "#636363"),
    ] {
        let formats = formats(text);
        assert_eq!(formats.hex, expected, "{text}");
        assert_eq!(formats.notes, [ColorNote::Limited], "{text}");
    }
}

#[test]
fn colors_outside_srgb_get_a_close_match_and_a_warning() {
    let match_of = |text: &str| read_color(text).map(|color| color.close_match());
    assert_eq!(
        match_of("hsl(240 150% 50%)"),
        Ok(Some(CloseMatch::LessChroma))
    );
    assert_eq!(match_of("hsl(120 150% 50%)"), Ok(Some(CloseMatch::White)));
    assert_eq!(match_of("hsl(120 150% 0%)"), Ok(None));
    assert_eq!(match_of("hsl(0 0% 101%)"), Ok(Some(CloseMatch::White)));
    assert_eq!(match_of("hsl(0 0% -1%)"), Ok(Some(CloseMatch::Black)));
    assert_eq!(match_of("oklch(1 0.2 90)"), Ok(Some(CloseMatch::White)));
    assert_eq!(match_of("oklch(0 0.2 90)"), Ok(Some(CloseMatch::Black)));
}

/// The primary colors sit on the edge of sRGB, where rounding could push them
/// out.
#[test]
fn colors_on_the_edge_of_srgb_do_not_warn() {
    for text in ["red", "lime", "blue", "yellow", "aqua", "magenta", "white"] {
        let shown = formats(text);
        for form in [&shown.hsl, &shown.oklch] {
            assert_eq!(formats(form).notes, [], "{form}");
            assert_eq!(formats(form).hex, shown.hex, "{form}");
        }
    }
}

/// The values of these two are in section 7 of CSS Color 4.
#[test]
fn oklch_values_printed_in_the_specification() {
    assert_eq!(formats("blue").oklch, "oklch(0.45201 0.31321 264.052)");
    assert_eq!(formats("yellow").oklch, "oklch(0.96798 0.21101 109.769)");
}

#[test]
fn names_ignore_case() {
    assert_eq!(hex("RebeccaPurple"), "#663399");
    assert_eq!(hex("darkslategrey"), hex("DarkSlateGray"));
    assert_eq!(hex("transparent"), "#00000000");
    assert_eq!(formats("Transparent").rgb, "rgb(0 0 0 / 0%)");
    assert_eq!(formats("tomato").rgb, "rgb(255 99 71)");
}

/// A name made only of hex digits would hide the hex color without a sign.
#[test]
fn the_names_are_sorted_and_never_look_like_hex() {
    assert!(NAMES.is_sorted_by(|(a, _), (b, _)| a < b));
    for (name, _) in NAMES {
        assert!(name.bytes().any(|byte| !byte.is_ascii_hexdigit()), "{name}");
    }
}

#[test]
fn transparency_keeps_what_was_typed() {
    for (text, expected) in [
        ("rgb(0 0 0 / 53.5%)", "rgb(0 0 0 / 53.5%)"),
        ("rgb(0 0 0 / 0.333)", "rgb(0 0 0 / 33.3%)"),
        ("rgb(0 0 0 / 0.5)", "rgb(0 0 0 / 50%)"),
        ("#0000", "rgb(0 0 0 / 0%)"),
        ("#00000001", "rgb(0 0 0 / 0.4%)"),
        ("#000000fe", "rgb(0 0 0 / 99.6%)"),
        ("rgb(0 0 0 / 99.99999%)", "rgb(0 0 0)"),
    ] {
        assert_eq!(formats(text).rgb, expected, "{text}");
    }
}

#[test]
fn text_that_is_not_a_color_is_refused() {
    assert_eq!(error(""), ColorError::Empty);
    assert_eq!(error(" \n"), ColorError::Empty);
    for text in [
        "hello",
        "light blue",
        "currentcolor",
        "3b82fz",
        "#3B82F6 or so (maybe)",
        "rgb",
        "rgb (1 2 3)",
        &"a".repeat(501),
        &format!("rgb({})", "1 ".repeat(1000)),
    ] {
        match error(text) {
            ColorError::NotAColor => {}
            ColorError::HexDigit { position } => {
                assert_eq!((text.get(..1), position), (Some("#"), 8))
            }
            other => panic!("{text}: {other:?}"),
        }
    }
    assert_eq!(
        error("hwb(194 0% 0%)"),
        ColorError::OtherFunction {
            name: "hwb".to_owned()
        }
    );
}

#[test]
fn mistakes_inside_a_function_are_named() {
    use Function::{Hsl, Oklch, Rgb};
    for (text, expected) in [
        ("rgb(1 2 3", ColorError::Unclosed),
        ("rgb(1 2)", ColorError::ValueCount { function: Rgb }),
        ("rgb()", ColorError::ValueCount { function: Rgb }),
        ("rgb(1,,2,3,4,5)", ColorError::ValueCount { function: Rgb }),
        ("rgb(1 2 3 4)", ColorError::Separators { function: Rgb }),
        ("rgb(1, 2 3)", ColorError::Separators { function: Rgb }),
        ("rgb(1, 2, 3 / 4)", ColorError::Separators { function: Rgb }),
        (
            "oklch(0.7, 0.1, 150)",
            ColorError::Separators { function: Oklch },
        ),
        ("rgb(1%, 2, 3)", ColorError::MixedRgb),
        ("hsl(1, 2, 3)", ColorError::MissingPercent),
        (
            "hsl(10% 20% 30%)",
            ColorError::WrongKind {
                function: Hsl,
                position: 5,
            },
        ),
        (
            "rgb(1 2deg 3)",
            ColorError::WrongKind {
                function: Rgb,
                position: 7,
            },
        ),
        ("rgb(1 2 3);", ColorError::Unexpected { position: 11 }),
        ("rgb(1 2 3px)", ColorError::Unexpected { position: 10 }),
        ("rgb(1 é 3)", ColorError::Unexpected { position: 7 }),
        ("rgb(1. 2 3)", ColorError::Unexpected { position: 6 }),
        (
            "rgb(from red r g b)",
            ColorError::Unexpected { position: 5 },
        ),
        ("rgb(1 2 1e999)", ColorError::TooLarge { position: 9 }),
        ("hsl(1e7 1% 1%)", ColorError::TooLarge { position: 5 }),
        ("hsl(0 10001 1%)", ColorError::TooLarge { position: 7 }),
        ("hsl(0 1% -10001%)", ColorError::TooLarge { position: 10 }),
    ] {
        assert_eq!(error(text), expected, "{text}");
    }
}

#[test]
#[ignore = "takes minutes without optimization, run it after changing a formula"]
fn every_srgb_color_comes_back_from_its_shown_text() {
    for value in 0..=0xFF_FFFF_u32 {
        let [_, red, green, blue] = value.to_be_bytes();
        assert_shown_text_comes_back([red, green, blue, 255]);
    }
}

fn assert_shown_text_comes_back(rgba: [u8; 4]) {
    let shown = Color::from_rgba8(rgba).formats();
    for form in [&shown.hex, &shown.rgb, &shown.hsl, &shown.oklch] {
        let back = formats(form);
        assert_eq!(back.hex, shown.hex, "{form}");
        assert_eq!(back.notes, shown.notes, "{form}");
    }
}

fn number() -> impl Strategy<Value = String> {
    prop_oneof![
        "[-+]?[0-9]{1,7}(\\.[0-9]{1,9})?(e-?[0-9]{1,2})?",
        "-?[01]?\\.[0-9]{1,6}",
        Just("none".to_owned()),
    ]
}

proptest! {
    #[test]
    fn shown_text_comes_back(rgba in any::<[u8; 4]>()) {
        assert_shown_text_comes_back(rgba);
    }

    #[test]
    fn dark_and_edge_colors_come_back(
        rgb in proptest::array::uniform3(prop_oneof![0..=3_u8, 252..=255_u8]),
    ) {
        assert_shown_text_comes_back([rgb[0], rgb[1], rgb[2], 255]);
    }

    /// The same colors with whole numbers only, so nothing is lost on the way.
    #[test]
    fn hsl_agrees_with_exact_arithmetic(
        hue in 0..360_i64,
        saturation in 0..=100_i64,
        lightness in 0..=100_i64,
    ) {
        let channel = |offset: i64| {
            let place = (offset * 30 + hue) % 360;
            let part = (place - 90).min(270 - place).clamp(-30, 30);
            let reach = saturation * lightness.min(100 - lightness);
            // Out of 300,000.
            let value = lightness * 3000 - reach * part;
            (value * 255 * 2 + 300_000) / 600_000
        };
        prop_assert_eq!(
            formats(&format!("hsl({hue} {saturation}% {lightness}%)")).rgb,
            format!("rgb({} {} {})", channel(0), channel(8), channel(4))
        );
    }

    #[test]
    fn no_text_panics(text in any::<String>()) {
        let _ = convert_color(&text);
    }

    #[test]
    fn nothing_shaped_like_a_color_panics(
        text in "(#|rgb\\(|hsla?\\(|oklch\\()?[ 0-9a-fx%,/.+e\u{301}-]{0,30}\\)?",
    ) {
        let _ = convert_color(&text);
    }

    /// Whatever the numbers are, the result can be read again. A channel that
    /// was no whole number may come back one step away.
    #[test]
    fn every_number_gives_readable_text(
        function in prop_oneof![Just("rgb"), Just("hsl"), Just("oklch")],
        numbers in proptest::array::uniform4(number()),
        percent in any::<[bool; 4]>(),
    ) {
        let [a, b, c, d] = std::array::from_fn(|at| {
            let sign = percent[at] && numbers[at] != "none" && (at > 0 || function != "hsl");
            format!("{}{}", numbers[at], if sign { "%" } else { "" })
        });
        let text = match function {
            "oklch" => format!("oklch({a} {b} {} / {d})", numbers[2]),
            _ => format!("{function}({a} {b} {c} / {d})"),
        };
        match convert_color(&text) {
            Ok(shown) => {
                let bytes = |text: &str| read_color(text).map(|color| color.channels().map(to_byte));
                let expected = bytes(&shown.hex)?;
                prop_assert_eq!(bytes(&shown.rgb)?, expected);
                for (back, expected) in bytes(&shown.hsl)?.into_iter().zip(expected) {
                    prop_assert!(back.abs_diff(expected) <= 1, "{} from {}", shown.hsl, text);
                }
                prop_assert!(convert_color(&shown.oklch).is_ok(), "{}", shown.oklch);
                for form in [&shown.rgb, &shown.hsl, &shown.oklch] {
                    prop_assert!(!form.contains("NaN") && !form.contains("inf"), "{}", form);
                }
            }
            Err(error) => {
                let too_large = matches!(error, ColorError::TooLarge { .. });
                prop_assert!(too_large, "{}: {}", text, error);
            }
        }
    }

    #[test]
    fn a_close_match_keeps_lightness_and_hue(
        lightness in 0.02..0.98_f64,
        chroma in 0.0..1.0_f64,
        hue in 0.0..360.0_f64,
    ) {
        let given = Oklch { lightness, chroma, hue };
        let shown = Oklch::from_srgb(given.with_less_chroma());
        prop_assert!((shown.lightness - lightness).abs() < 1e-6);
        prop_assert!(shown.chroma <= chroma + 1e-6);
        let turn = (shown.hue - hue).abs();
        prop_assert!(shown.chroma < 1e-3 || turn.min(360.0 - turn) < 1e-3);
    }

    #[test]
    fn a_whole_turn_changes_nothing(hue in 0..360_i32, turns in -20..20_i32) {
        let around = hue + turns * 360;
        prop_assert_eq!(
            formats(&format!("oklch(0.6 0.1 {around})")),
            formats(&format!("oklch(0.6 0.1 {hue})"))
        );
        prop_assert_eq!(
            formats(&format!("hsl({around} 40% 60%)")),
            formats(&format!("hsl({hue} 40% 60%)"))
        );
    }
}
