//! Names of the design tokens. The values live in `apps/desktop/ui`, in
//! `tokens.css`, as custom properties: `ground.inside` is
//! `--sneck-ground-inside`.
//!
//! `leave` and the names under it mean "this leaves the computer" and nothing
//! else.

/// A group of names, and what the group is called in TypeScript.
pub struct TokenGroup {
    pub name: &'static str,
    pub tokens: &'static [&'static str],
}

pub const TOKENS: &[TokenGroup] = &[
    TokenGroup {
        name: "Color",
        tokens: &[
            "ground.inside",
            "ground.outside",
            "ground.hover",
            "ground.menu",
            "text",
            "text.secondary",
            "text.outside",
            "text.on-ink",
            "border.control",
            "line",
            "focus",
            "ink",
            "ink.hover",
            "ink.pressed",
            "leave",
            "leave.hover",
            "leave.pressed",
            "leave.mark",
            "danger",
            "danger.soft",
            "danger.hold",
            "warning",
            "warning.soft",
            "success",
            "success.soft",
        ],
    },
    // From the smallest step to the largest.
    TokenGroup {
        name: "Space",
        tokens: &[
            "space.1", "space.2", "space.3", "space.4", "space.5", "space.6", "space.7", "space.8",
            "space.9", "space.10",
        ],
    },
    TokenGroup {
        name: "Control",
        tokens: &["control.small", "control.medium", "control.large"],
    },
    TokenGroup {
        name: "Radius",
        tokens: &["radius.control", "radius.menu", "radius.window"],
    },
    TokenGroup {
        name: "Shadow",
        tokens: &["shadow.none", "shadow.low", "shadow.middle", "shadow.high"],
    },
    TokenGroup {
        name: "Font",
        tokens: &["font.reading", "font.exact"],
    },
    // Each size comes with its line height, as `--sneck-size-body-line`.
    TokenGroup {
        name: "Size",
        tokens: &[
            "size.note",
            "size.small",
            "size.body",
            "size.title",
            "size.search",
            "size.display",
        ],
    },
    TokenGroup {
        name: "Weight",
        tokens: &["weight.regular", "weight.strong"],
    },
    TokenGroup {
        name: "Icon",
        tokens: &["icon.size", "icon.stroke"],
    },
    TokenGroup {
        name: "Window",
        tokens: &[
            "window.width",
            "window.height",
            "window.inside",
            "window.outside",
            "window.row",
        ],
    },
    TokenGroup {
        name: "Motion",
        tokens: &[
            "motion.step",
            "motion.open",
            "motion.cross",
            "motion.release",
            "motion.reduced",
        ],
    },
];

/// The custom property that holds a token's value.
pub fn property(token: &str) -> String {
    format!("--sneck-{}", token.replace('.', "-"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_token_has_its_own_property() {
        let tokens = || TOKENS.iter().flat_map(|group| group.tokens);
        let properties: BTreeSet<_> = tokens().map(|token| property(token)).collect();
        assert_eq!(properties.len(), tokens().count());
        assert!(properties.contains("--sneck-text-on-ink"));
        for property in properties {
            let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            assert!(property.chars().all(allowed), "{property}");
        }
    }
}
