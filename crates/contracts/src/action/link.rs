use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Reach;
use crate::names::Destination;

/// What a link leads to, which its part before the colon says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LinkKind {
    /// `http` and `https`. `Destination::of_link` says where it leads.
    Web,
    /// `mailto`. It names no host, so all that it carries counts as leaving.
    Mail,
    /// A page of the system's own settings.
    Settings,
    /// Another app. Sneck cannot see what that app does with the link.
    App,
}

/// macOS and Windows.
const SETTINGS: [&str; 2] = ["x-apple.systempreferences", "ms-settings"];

/// Links that run a script or a command, install something, open a file, or show
/// the files of a server as if they were here. `url`, `view-source` and `ie.http`
/// only wrap another link.
const REFUSED: [&str; 23] = [
    "applescript",
    "data",
    "file",
    "hcp",
    "ie.http",
    "itms-services",
    "javascript",
    "jnlp",
    "jnlps",
    "mhtml",
    "mk",
    "ms-appinstaller",
    "ms-help",
    "ms-its",
    "ms-msdt",
    "ms-officecmd",
    "res",
    "search",
    "search-ms",
    "shell",
    "url",
    "vbscript",
    "view-source",
];

impl LinkKind {
    /// Nothing for a link that nobody may open: one that runs something, and one
    /// that is not written plainly. A quotation mark, for example, can add
    /// options to the command that opens the other app.
    pub fn of(link: &str) -> Option<Self> {
        let (scheme, rest) = link.split_once(':')?;
        let scheme = scheme.to_ascii_lowercase();
        // One letter alone is a drive, as in `C:\a.exe`.
        let named = scheme.len() > 1
            && scheme.starts_with(|one: char| one.is_ascii_alphabetic())
            && scheme
                .bytes()
                .all(|one| one.is_ascii_alphanumeric() || b"+-.".contains(&one));
        if !named
            || rest.contains(|one: char| one.is_control() || one.is_whitespace() || one == '"')
        {
            return None;
        }
        match scheme.as_str() {
            "http" | "https" => Destination::of_link(link).map(|_| Self::Web),
            "mailto" => Some(Self::Mail),
            scheme if REFUSED.contains(&scheme) => None,
            scheme if SETTINGS.contains(&scheme) && rest.bytes().all(is_in_page_name) => {
                Some(Self::Settings)
            }
            _ => Some(Self::App),
        }
    }

    pub fn reach(self) -> Reach {
        match self {
            Self::Web | Self::Mail => Reach::Outside,
            Self::Settings => Reach::Computer,
            Self::App => Reach::Unseen,
        }
    }

    /// A step of a model opens no other kind.
    pub fn is_for_ai(self) -> bool {
        matches!(self, Self::Web | Self::Mail)
    }
}

/// What the names of settings pages are made of. A link with more than that
/// could carry something else, so it counts as one of another app.
fn is_in_page_name(one: u8) -> bool {
    one.is_ascii_alphanumeric() || b"-_.?=&".contains(&one)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_says_how_far_a_link_reaches() {
        for (link, kind, reach, for_ai) in [
            (
                "https://example.com/a?q=1#b",
                LinkKind::Web,
                Reach::Outside,
                true,
            ),
            ("HTTP://localhost:3000", LinkKind::Web, Reach::Outside, true),
            (
                "mailto:ann@example.com?subject=x&body=the+secret",
                LinkKind::Mail,
                Reach::Outside,
                true,
            ),
            (
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                LinkKind::Settings,
                Reach::Computer,
                false,
            ),
            (
                "ms-settings:privacy-microphone",
                LinkKind::Settings,
                Reach::Computer,
                false,
            ),
            (
                "smb://evil.example/share",
                LinkKind::App,
                Reach::Unseen,
                false,
            ),
            (
                "microsoft-edge:https://evil.example/x",
                LinkKind::App,
                Reach::Unseen,
                false,
            ),
            ("notes://today", LinkKind::App, Reach::Unseen, false),
            (
                "ms-settings://evil.example/x",
                LinkKind::App,
                Reach::Unseen,
                false,
            ),
        ] {
            assert_eq!(LinkKind::of(link), Some(kind), "{link}");
            assert_eq!(kind.reach(), reach, "{link}");
            assert_eq!(kind.is_for_ai(), for_ai, "{link}");
        }
    }

    #[test]
    fn a_link_that_runs_something_or_is_not_plain_is_refused() {
        for scheme in REFUSED {
            assert_eq!(LinkKind::of(&format!("{scheme}:x")), None, "{scheme}");
            let shouted = format!("{}://x", scheme.to_uppercase());
            assert_eq!(LinkKind::of(&shouted), None, "{shouted}");
        }
        for link in [
            "",
            "example.com",
            ":x",
            r"C:\Windows\System32\calc.exe",
            "c:/a.exe",
            " javascript:alert(1)",
            "java\nscript:alert(1)",
            "1password:x",
            "https://good.example@evil.example/",
            "https:evil.example",
            "mailto:ann@example.com\"/a",
            "notes://x\u{1b}y",
            "notes://x --run",
            "ms-settings:privacy https://evil.example",
        ] {
            assert_eq!(LinkKind::of(link), None, "{link:?}");
        }
    }
}
