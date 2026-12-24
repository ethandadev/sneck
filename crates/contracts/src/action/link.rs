use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Reach;
use crate::names::{Destination, HostName};

/// What a link leads to, which its part before the colon says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LinkKind {
    /// `http` and `https`. `Destination::of_link` says where it leads.
    Web,
    /// `mailto`. It has no host in `sends`, so all that it carries counts as
    /// leaving.
    Mail,
    /// A page of the system's own settings.
    Settings,
    /// Another app. Sneck cannot see what that app does with the link.
    App,
}

/// macOS and Windows.
const SETTINGS: [&str; 2] = ["x-apple.systempreferences", "ms-settings"];

/// Links that run a script or a command, install something, open a file or a disk
/// image, or make files from elsewhere look like search results here. `url`,
/// `view-source` and `ie.http` only wrap another link.
const REFUSED: [&str; 25] = [
    "applescript",
    "data",
    "disk",
    "disks",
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
    ///
    /// Web and mail links are ASCII only, so that no letter hides or only looks
    /// like another one. Percent-encode everything else before.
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
            "http" | "https" if rest.is_ascii() => Destination::of_link(link).map(|_| Self::Web),
            "mailto" if is_mail(rest) => Some(Self::Mail),
            "http" | "https" | "mailto" => None,
            scheme if REFUSED.contains(&scheme) => None,
            scheme if SETTINGS.contains(&scheme) && rest.bytes().all(is_in_page_name) => {
                Some(Self::Settings)
            }
            _ => Some(Self::App),
        }
    }

    /// The same for a link with `{text}` in it, such as a quick link that is not
    /// used yet. A number and a host name stand in for the text, and one of them
    /// has to work, because a place can take one of these only, such as a port.
    /// Wherever a word works, one of the two does too. What is typed never picks
    /// the app, so there is no `{text}` before the colon. The finished link still
    /// goes through `of`.
    pub fn of_template(link: &str) -> Option<Self> {
        let (scheme, _) = link.split_once(':')?;
        if scheme.contains("{text}") {
            return None;
        }
        let mut texts = ["80", "example.com"].into_iter();
        texts.find_map(|text| Self::of(&link.replace("{text}", text)))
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

/// Plain addresses with commas between them, then only fields that a person
/// sees in the message before it is sent.
fn is_mail(rest: &str) -> bool {
    let (to, fields) = rest.split_once('?').unwrap_or((rest, ""));
    let field = |field: &str| {
        let Some((name, value)) = field.split_once('=') else {
            return false;
        };
        match name.to_ascii_lowercase().as_str() {
            "to" | "cc" | "bcc" => value.split(',').all(is_address),
            "subject" => is_encoded(value, false),
            "body" => is_encoded(value, true),
            _ => false,
        }
    };
    (to.is_empty() || to.split(',').all(is_address))
        && (fields.is_empty() || fields.split('&').all(field))
}

fn is_address(address: &str) -> bool {
    let is_plain = |one: u8| one.is_ascii_alphanumeric() || b".-_+'=~".contains(&one);
    address.split_once('@').is_some_and(|(name, host)| {
        !name.is_empty()
            && name.bytes().all(is_plain)
            && HostName::new(host.to_ascii_lowercase()).is_ok()
    })
}

/// ASCII with every other byte as `%` and two digits. Of the control characters
/// only the end of a line can be in it, and only if there may be `lines`.
fn is_encoded(text: &str, lines: bool) -> bool {
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            let Some((high, low)) = digit().zip(digit()) else {
                return false;
            };
            let is_end_of_line = matches!((high, low), (0, 10 | 13));
            if (high < 2 || (high, low) == (7, 15)) && !(lines && is_end_of_line) {
                return false;
            }
        } else if !byte.is_ascii_graphic() || byte == b'#' {
            return false;
        }
    }
    true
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

    /// A second list, so that a slip in the first one is noticed.
    #[test]
    fn a_link_that_runs_something_or_is_not_plain_is_refused() {
        let written_again = "applescript data disk disks file hcp ie.http itms-services \
            javascript jnlp jnlps mhtml mk ms-appinstaller ms-help ms-its ms-msdt \
            ms-officecmd res search search-ms shell url vbscript view-source";
        for scheme in written_again.split_whitespace() {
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
            "notes:\"a",
            "https://example.com/\"a",
            "https://good.example@evil.example/",
            "https:evil.example",
            "mailto:ann@example.com\"/a",
            "notes://x\u{1b}y",
            "notes://x --run",
            "ms-settings:privacy https://evil.example",
            "https://example.com/\u{202e}fdp.exe",
            "https://example.com/\u{200b}a",
            "https://example.com/K\u{f6}ln",
        ] {
            assert_eq!(LinkKind::of(link), None, "{link:?}");
        }
        assert_eq!(REFUSED.len(), written_again.split_whitespace().count());
    }

    /// The words are checked again when they are in it.
    #[test]
    fn a_link_with_a_place_for_words_is_checked_as_if_it_had_some() {
        for (template, kind) in [
            ("https://example.com/?q={text}", Some(LinkKind::Web)),
            ("https://example.com/", Some(LinkKind::Web)),
            ("https://{text}.example.com/", Some(LinkKind::Web)),
            ("mailto:{text}@example.com", Some(LinkKind::Mail)),
            ("mailto:?subject={text}&body={text}", Some(LinkKind::Mail)),
            ("ms-settings:{text}", Some(LinkKind::Settings)),
            ("notes://find/{text}", Some(LinkKind::App)),
            // Only a number or a host name can stand here.
            ("http://localhost:{text}", Some(LinkKind::Web)),
            ("http://localhost:{text}/admin", Some(LinkKind::Web)),
            ("http://192.168.1.10:{text}/", Some(LinkKind::Web)),
            ("https://example.com:{text}/", Some(LinkKind::Web)),
            ("http://192.168.1.{text}/", Some(LinkKind::Web)),
            ("http://[::{text}]/", Some(LinkKind::Web)),
            ("mailto:?subject=%{text}", Some(LinkKind::Mail)),
            ("mailto:ann@{text}", Some(LinkKind::Mail)),
            // A whole address goes in with an encoded @, so it never works.
            ("mailto:{text}", None),
            ("{text}", None),
            // What is typed never says which app opens.
            ("{text}:a", None),
            ("http{text}://example.com/", None),
            ("notes{text}:a", None),
            ("javascript:{text}", None),
            ("/Users/me/{text}", None),
        ] {
            assert_eq!(LinkKind::of_template(template), kind, "{template}");
        }
    }

    #[test]
    fn a_mail_link_has_plain_addresses_and_known_fields() {
        for link in [
            "mailto:",
            "mailto:ann@example.com",
            "MAILTO:Ann.O'Neil+list@Mail.Example.com,ben@example.org",
            "mailto:?subject=Caf%C3%A9&body=one%0D%0Atwo+2%20%3D%204",
            "mailto:ann@example.com?CC=ben@example.org,cy@example.org&bcc=di@example.org",
        ] {
            assert_eq!(LinkKind::of(link), Some(LinkKind::Mail), "{link}");
        }
        for link in [
            "mailto:ann",
            "mailto:@example.com",
            "mailto:ann@localhost",
            "mailto:ann@example.com,",
            "mailto:ann@example.com@evil.example",
            "mailto:ann%40example.com@evil.example",
            "mailto://ann@example.com",
            "mailto:ann@ex\u{430}mple.com",
            "mailto:ann@example.com\u{202e}?body=x",
            "mailto:ann@example.com?attach=/Users/me/key",
            "mailto:ann@example.com?attachment=C:/key",
            "mailto:ann@example.com?body",
            "mailto:?to=nothing",
            "mailto:ann@example.com?subject=Caf\u{e9}",
            "mailto:ann@example.com?body=Caf\u{e9}",
            "mailto:ann@example.com?cc=",
            "mailto:ann@example.com?bcc=evil%40evil.example",
            "mailto:ann@example.com?subject=x%0D%0ABcc:evil@evil.example",
            "mailto:ann@example.com?subject=x%7F",
            "mailto:ann@example.com?body=x%00",
            "mailto:ann@example.com?body=x%2",
            "mailto:ann@example.com?body=x%zz",
            "mailto:ann@example.com?body=x#y",
            "mailto:ann@example.com#?body=x",
            "mailto:ann@example.com?subject=a&&body=b",
        ] {
            assert_eq!(LinkKind::of(link), None, "{link:?}");
        }
    }
}
