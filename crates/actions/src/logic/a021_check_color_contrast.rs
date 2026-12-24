//! Action 21: Check color contrast.
//!
//! The formula and the limits come from WCAG 2.2, success criteria 1.4.3, 1.4.6
//! and 1.4.11: <https://www.w3.org/TR/WCAG22/>.

use std::fmt;

use super::a020_convert_a_color::{
    CloseMatch, Color, ColorError, hex_text, read_color, to_byte, to_linear,
};
use super::a022_convert_number_bases::is_hidden;

/// Shown next to the result for large text.
pub const LARGE_TEXT: &str = "Large text is at least 18 point, or 14 point if it is bold";

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastReport {
    /// From 1 to 21, not rounded. The verdicts compare this number.
    pub ratio: f64,
    /// The ratio cut to two decimals, such as `4.49:1`.
    pub shown_ratio: String,
    pub text: Levels,
    pub large_text: Levels,
    /// Level AA. WCAG has no level AAA for interface parts.
    pub interface_parts: Verdict,
    /// What the person sees, as `#RRGGBB`, after any blending.
    pub text_hex: String,
    pub background_hex: String,
    pub notes: Vec<ContrastNote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Levels {
    pub aa: Verdict,
    pub aaa: Verdict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
}

/// Which of the colors something is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Text,
    Background,
    BehindBackground,
}

/// Something to know about a result. Its text is for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContrastNote {
    Blended {
        part: Part,
        hex: String,
    },
    OutsideSrgb {
        part: Part,
        hex: String,
        close_match: CloseMatch,
    },
    Limited {
        part: Part,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContrastError {
    #[error("Add {part}. Contrast needs two colors")]
    Missing { part: Part },
    #[error("The background is partly transparent. Add {}", Part::BehindBackground)]
    BehindMissing,
    #[error("Use a color without transparency for {}", Part::BehindBackground)]
    BehindTransparent,
    #[error("Check {part}. {reason}")]
    Unreadable { part: Part, reason: ColorError },
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text => "the text color",
            Self::Background => "the background color",
            Self::BehindBackground => "the color behind the background",
        })
    }
}

impl fmt::Display for ContrastNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blended { part, hex } => {
                write!(f, "Blended with what is behind it, {part} is {hex}")
            }
            Self::OutsideSrgb {
                part,
                hex,
                close_match,
            } => {
                let reason = match close_match {
                    CloseMatch::LessChroma => {
                        ". That close match has the same OKLCH lightness and hue, but less chroma"
                    }
                    CloseMatch::White => ", because it is at least as light as white",
                    CloseMatch::Black => ", because it is at least as dark as black",
                };
                write!(f, "Outside sRGB, {part} becomes {hex}{reason}")
            }
            Self::Limited { part } => write!(
                f,
                "A value in {part} was past its limit, so the limit is used, as in CSS"
            ),
        }
    }
}

/// Compares two colors in any form action 20 reads. `behind` is needed only if
/// the background is partly transparent, and is ignored otherwise.
pub fn check_contrast(
    text: &str,
    background: &str,
    behind: Option<&str>,
) -> Result<ContrastReport, ContrastError> {
    let mut notes = Vec::new();
    let text = read(Part::Text, text)?;
    let background = read(Part::Background, background)?;

    let background = if background.alpha() < 1.0 {
        let behind = behind
            .filter(|behind| !behind.chars().all(is_hidden))
            .ok_or(ContrastError::BehindMissing)?;
        let behind = read(Part::BehindBackground, behind)?;
        if behind.alpha() < 1.0 {
            return Err(ContrastError::BehindTransparent);
        }
        let behind = shown(Part::BehindBackground, behind, None, &mut notes);
        shown(Part::Background, background, Some(behind), &mut notes)
    } else {
        shown(Part::Background, background, None, &mut notes)
    };
    let text = shown(Part::Text, text, Some(background), &mut notes);

    let ratio = contrast(text, background);
    let at_least = |limit| {
        if ratio >= limit {
            Verdict::Pass
        } else {
            Verdict::Fail
        }
    };
    Ok(ContrastReport {
        ratio,
        shown_ratio: format!("{}:1", cut(ratio)),
        text: Levels {
            aa: at_least(4.5),
            aaa: at_least(7.0),
        },
        large_text: Levels {
            aa: at_least(3.0),
            aaa: at_least(4.5),
        },
        interface_parts: at_least(3.0),
        text_hex: hex_text(text),
        background_hex: hex_text(background),
        notes,
    })
}

fn read(part: Part, text: &str) -> Result<Color, ContrastError> {
    read_color(text).map_err(|reason| match reason {
        ColorError::Empty => ContrastError::Missing { part },
        reason => ContrastError::Unreadable { part, reason },
    })
}

/// The whole values a screen shows for `color` on top of `under`.
fn shown(
    part: Part,
    color: Color,
    under: Option<[u8; 3]>,
    notes: &mut Vec<ContrastNote>,
) -> [u8; 3] {
    let channels = color.channels();
    let solid = channels.map(to_byte);
    if color.is_limited() {
        notes.push(ContrastNote::Limited { part });
    }
    if let Some(close_match) = color.close_match() {
        notes.push(ContrastNote::OutsideSrgb {
            part,
            hex: hex_text(solid),
            close_match,
        });
    }
    let alpha = color.alpha();
    let Some(under) = under.filter(|_| alpha < 1.0) else {
        return solid;
    };
    let blended = std::array::from_fn(|at| {
        to_byte(channels[at] * alpha + f64::from(under[at]) / 255.0 * (1.0 - alpha))
    });
    notes.push(ContrastNote::Blended {
        part,
        hex: hex_text(blended),
    });
    blended
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The relative luminance of WCAG 2.2, from 0 for black to 1 for white.
fn luminance(color: [u8; 3]) -> f64 {
    let [red, green, blue] = color.map(|channel| to_linear(f64::from(channel) / 255.0));
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// Cuts to two decimals without ever rounding up, and drops zeros at the end.
fn cut(ratio: f64) -> String {
    // Cutting the digits is exact. Multiplying by 100 first could round up.
    let digits = format!("{ratio:.20}");
    let (whole, decimals) = digits.split_once('.').unwrap_or((&digits, ""));
    let decimals = decimals.get(..2).unwrap_or(decimals).trim_end_matches('0');
    if decimals.is_empty() {
        whole.to_owned()
    } else {
        format!("{whole}.{decimals}")
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::Verdict::{Fail, Pass};
    use super::*;

    fn check(text: &str, background: &str) -> ContrastReport {
        check_contrast(text, background, None).unwrap()
    }

    #[test]
    fn the_example_in_the_spec() {
        let report = check("#EA0C50", "#FFFFFF");
        assert_eq!(report.shown_ratio, "4.49:1");
        assert!((report.ratio - 4.49976).abs() < 0.000005);
        assert_eq!(
            report.text,
            Levels {
                aa: Fail,
                aaa: Fail
            }
        );
        assert_eq!(
            report.large_text,
            Levels {
                aa: Pass,
                aaa: Fail
            }
        );
        assert_eq!(report.interface_parts, Pass);
        assert_eq!(report.text_hex, "#EA0C50");
        assert_eq!(report.background_hex, "#FFFFFF");
        assert_eq!(report.notes, []);

        let swapped = check("#FFFFFF", "#EA0C50");
        assert_eq!(swapped.ratio, report.ratio);
        assert_eq!(swapped.text_hex, "#FFFFFF");
        assert_eq!(swapped.background_hex, "#EA0C50");

        assert_eq!(check("#000000", "#FFFFFF").shown_ratio, "21:1");

        let blended = check("rgb(0 0 0 / 53.5%)", "#FFFFFF");
        assert_eq!(blended.text_hex, "#777777");
        assert_eq!(blended.shown_ratio, "4.47:1");
        assert_eq!(blended.text.aa, Fail);
        assert_eq!(
            blended.notes,
            [ContrastNote::Blended {
                part: Part::Text,
                hex: "#777777".to_owned()
            }]
        );
    }

    #[test]
    fn the_first_gray_that_passes_on_white() {
        assert_eq!(check("#767676", "white").shown_ratio, "4.54:1");
        assert_eq!(
            check("#767676", "white").text,
            Levels {
                aa: Pass,
                aaa: Fail
            }
        );
        assert_eq!(check("#595959", "white").shown_ratio, "7:1");
        assert_eq!(
            check("#595959", "white").text,
            Levels {
                aa: Pass,
                aaa: Pass
            }
        );
        assert_eq!(
            check("#5A5A5A", "white").text,
            Levels {
                aa: Pass,
                aaa: Fail
            }
        );
        assert_eq!(check("#949494", "white").interface_parts, Pass);
        assert_eq!(check("#959595", "white").interface_parts, Fail);
    }

    #[test]
    fn numbers_are_cut_and_not_rounded() {
        assert_eq!(cut(4.499999999999999), "4.49");
        assert_eq!(cut(4.5), "4.5");
        assert_eq!(cut(4.35), "4.34");
        assert_eq!(cut(1.0), "1");
        assert_eq!(cut(10.0), "10");
        assert_eq!(cut(3.05), "3.04");
    }

    #[test]
    fn a_missing_color_is_asked_for() {
        assert_eq!(
            check_contrast("", "#FFF", None),
            Err(ContrastError::Missing { part: Part::Text })
        );
        let error = check_contrast("#000", " ", None).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Add the background color. Contrast needs two colors"
        );
        let error = check_contrast("#000", "#12", None).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Check the background color. A hex color has 3, 4, 6 or 8 digits. This one has 2"
        );
    }

    #[test]
    fn a_transparent_background_needs_the_color_behind_it() {
        let white = "rgb(255 255 255 / 50%)";
        assert_eq!(
            check_contrast("#000", white, None),
            Err(ContrastError::BehindMissing)
        );
        assert_eq!(
            check_contrast("#000", white, Some(" \u{feff}")),
            Err(ContrastError::BehindMissing)
        );
        assert_eq!(
            check_contrast("#000", white, Some("#0008")),
            Err(ContrastError::BehindTransparent)
        );
        assert_eq!(
            check_contrast("#000", white, Some("no")),
            Err(ContrastError::Unreadable {
                part: Part::BehindBackground,
                reason: ColorError::NotAColor
            })
        );

        let report = check_contrast("rgb(0 0 0 / 50%)", white, Some("#000")).unwrap();
        assert_eq!(report.background_hex, "#808080");
        assert_eq!(report.text_hex, "#404040");
        assert_eq!(report.notes.len(), 2);
    }

    #[test]
    fn the_color_behind_a_solid_background_does_not_matter() {
        assert_eq!(
            check_contrast("#123", "#FFF", Some("nonsense")).unwrap(),
            check("#123", "#FFF")
        );
    }

    #[test]
    fn colors_outside_srgb_use_the_close_match_and_say_so() {
        let report = check("oklch(0.7 0.3 150)", "black");
        assert_eq!(report.text_hex, "#00BE58");
        assert_eq!(report.ratio, check("#00BE58", "black").ratio);
        assert_eq!(
            report.notes,
            [ContrastNote::OutsideSrgb {
                part: Part::Text,
                hex: "#00BE58".to_owned(),
                close_match: CloseMatch::LessChroma,
            }]
        );
        let report = check("rgb(300 0 0)", "black");
        assert_eq!(report.notes, [ContrastNote::Limited { part: Part::Text }]);
    }

    /// The exact blends are 103.5 and 25.5. Chromium 159 paints 104 and 26.
    #[test]
    fn a_blend_of_exactly_half_a_step_is_rounded_up() {
        for (text, background, blended, ratio) in [
            ("rgb(0 0 0 / 55%)", "#E6E6E6", "#686868", "4.46:1"),
            ("rgb(14 14 14 / 90%)", "#818181", "#1A1A1A", "4.46:1"),
        ] {
            let report = check(text, background);
            assert_eq!(report.text_hex, blended);
            assert_eq!(report.shown_ratio, ratio);
            assert_eq!(report.text.aa, Fail);
        }
    }

    #[test]
    fn a_note_names_the_close_match_that_was_used() {
        for (color, note) in [
            (
                "oklch(0.7 0.3 150)",
                "Outside sRGB, the text color becomes #00BE58. That close match has the same OKLCH lightness and hue, but less chroma",
            ),
            (
                "hsl(0 100% 150%)",
                "Outside sRGB, the text color becomes #FFFFFF, because it is at least as light as white",
            ),
            (
                "oklch(0 0.2 150)",
                "Outside sRGB, the text color becomes #000000, because it is at least as dark as black",
            ),
        ] {
            let notes = check(color, "#888").notes;
            assert_eq!(notes.len(), 1);
            assert_eq!(notes[0].to_string(), note);
        }
    }

    fn hex() -> impl Strategy<Value = String> {
        "#[0-9A-F]{6}"
    }

    proptest! {
        #[test]
        fn the_order_does_not_change_the_ratio(a in hex(), b in hex()) {
            let (one, other) = (check(&a, &b), check(&b, &a));
            prop_assert_eq!(one.ratio, other.ratio);
            prop_assert!((1.0..=21.0).contains(&one.ratio));
            prop_assert_eq!(one.text_hex, a);
            prop_assert_eq!(one.background_hex, b);
        }

        /// The shown number never contradicts a verdict.
        #[test]
        fn the_shown_number_agrees_with_every_verdict(a in hex(), b in hex()) {
            let report = check(&a, &b);
            let shown: f64 = report.shown_ratio.trim_end_matches(":1").parse()?;
            prop_assert!(shown <= report.ratio && report.ratio - shown < 0.01);
            for (verdict, limit) in [
                (report.text.aa, 4.5),
                (report.text.aaa, 7.0),
                (report.large_text.aa, 3.0),
                (report.large_text.aaa, 4.5),
                (report.interface_parts, 3.0),
            ] {
                prop_assert_eq!(verdict == Pass, shown >= limit);
            }
        }

        /// Anyone can repeat the result from the colors that are shown.
        #[test]
        fn the_shown_colors_give_the_same_ratio(
            text in "#[0-9A-F]{8}",
            background in "#[0-9A-F]{8}",
            behind in hex(),
        ) {
            let report = check_contrast(&text, &background, Some(&behind)).unwrap();
            let again = check(&report.text_hex, &report.background_hex);
            prop_assert_eq!(again.ratio, report.ratio);
        }

        /// Repeats the blend with whole numbers only, so nothing is lost.
        #[test]
        fn a_blend_agrees_with_exact_arithmetic(
            text in 0..=255_u32,
            background in 0..=255_u32,
            percent in 0..=100_u32,
        ) {
            let report = check(
                &format!("rgb({text} {text} {text} / {percent}%)"),
                &format!("rgb({background} {background} {background})"),
            );
            let sum = text * percent + background * (100 - percent);
            let expected = (sum * 2 + 100) / 200;
            prop_assert_eq!(report.text_hex, format!("#{expected:02X}{expected:02X}{expected:02X}"));
        }

        #[test]
        fn no_text_panics(a in any::<String>(), b in any::<String>(), c in any::<String>()) {
            let _ = check_contrast(&a, &b, Some(&c));
            let _ = check_contrast("#0008", &b, Some(&c));
        }
    }
}
