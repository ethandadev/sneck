//! Names and ids as checked text, so that a wrong one is stopped where it
//! comes in and not where it is used.

use std::net::{Ipv4Addr, Ipv6Addr};

use sha2::{Digest, Sha256};

use crate::capability::{is_link_file, is_local_path};
use crate::random::{RandomError, SecureRandom};

/// Text that breaks the rule of the type it was meant for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{text:?} is not a valid {kind}")]
pub struct BadName {
    pub kind: &'static str,
    pub text: String,
}

macro_rules! names {
    ($($(#[$doc:meta])* $name:ident: $rule:expr;)*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, ts_rs::TS)]
        #[ts(type = "string")]
        pub struct $name(String);

        impl $name {
            pub fn new(text: impl Into<String>) -> Result<Self, BadName> {
                let text = text.into();
                let rule: fn(&str) -> bool = $rule;
                if rule(&text) {
                    Ok(Self(text))
                } else {
                    Err(BadName { kind: stringify!($name), text })
                }
            }

            /// For a name written in the code. Panics if it breaks the rule.
            pub fn fixed(text: &'static str) -> Self {
                match Self::new(text) {
                    Ok(name) => name,
                    Err(error) => panic!("{error}"),
                }
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl std::borrow::Borrow<str> for $name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
            }
        }
    )*};
}

/// Letters, digits, `-` and `_`. Tool names sent to a model allow no more.
fn plain(text: &str, longest: usize) -> bool {
    (1..=longest).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Folder and command names in the public repository also have dots, such as
/// `http.cat`. None starts with one.
fn dotted(text: &str) -> bool {
    !text.starts_with('.') && plain(&text.replace('.', "-"), 100)
}

/// Windows drops a dot at the end of a name, and opens a device for names such
/// as `nul` and `con.a`, whatever folder they are in.
fn is_folder(text: &str) -> bool {
    let start = text
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_device = match start.as_bytes() {
        b"con" | b"prn" | b"aux" | b"nul" => true,
        [b'c', b'o', b'm', digit] | [b'l', b'p', b't', digit] => digit.is_ascii_digit(),
        _ => false,
    };
    dotted(text) && !text.ends_with('.') && !is_device
}

/// Two slashes together would be a server, also in the middle of a name. A file
/// that only stands for something else can lead to one too.
fn is_app(text: &str) -> bool {
    let is_path = match text.as_bytes() {
        [b'/' | b'\\', ..] => true,
        [drive, b':', ..] => drive.is_ascii_alphabetic(),
        _ => false,
    };
    let mut parts = text.split(['/', '\\']);
    // Windows names an app by a known folder and the rest of its path too.
    let is_file = text.contains(['/', '\\']);
    printable(text, 1024)
        && !(is_file && is_link_file(text))
        && match is_path {
            true => is_local_path(text),
            false => !parts.any(|part| ["", ".", ".."].contains(&part)),
        }
}

fn hexadecimal(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn labels(text: &str) -> bool {
    let label = |label: &str| {
        plain(label, 63)
            && !label.starts_with('-')
            && !label.ends_with('-')
            && !label.bytes().any(|byte| byte.is_ascii_uppercase())
    };
    text.len() <= 253 && text.split('.').all(label)
}

/// Browsers read a host whose last part is a number as an IPv4 address, also
/// when it is written like `0x7f.1`.
fn looks_like_a_number(host: &str) -> bool {
    let last = host.rsplit('.').next().unwrap_or_default();
    last.bytes().all(|byte| byte.is_ascii_digit()) || last.starts_with("0x")
}

fn host(text: &str) -> bool {
    text.contains('.') && !text.contains('_') && labels(text) && !looks_like_a_number(text)
}

fn destination(text: &str) -> bool {
    let end = text.find(']').map_or(0, |bracket| bracket + 1);
    let (host, port) = match text[end..].split_once(':') {
        Some((rest, port)) => (&text[..end + rest.len()], Some(port)),
        None => (text, None),
    };
    let port_fits = port.is_none_or(|port| {
        port.parse::<u16>()
            .is_ok_and(|number| number > 0 && number.to_string() == port)
    });
    let six = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    let host_fits = match six {
        Some(six) => six
            .parse::<Ipv6Addr>()
            .is_ok_and(|address| address.to_string() == six),
        None if looks_like_a_number(host) => host.parse::<Ipv4Addr>().is_ok(),
        None => labels(host),
    };
    port_fits && host_fits
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 6 | 8) && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}

fn printable(text: &str, longest: usize) -> bool {
    (1..=longest).contains(&text.len()) && !text.chars().any(char::is_control)
}

names! {
    /// An action, for example `clean-a-link`, or the name of an extension's tool.
    /// The ids in the catalog are held to a stricter rule by `ActionSpec::faults`.
    ActionId: dotted;
    /// One thing an action can do, for example `empty`.
    OperationId: |text| plain(text, 64);
    /// The name of an input, an output value or a form field.
    FieldName: |text| plain(text, 64);
    /// An extension's folder name in the public repository. Some have capitals,
    /// so see `ExtensionId::folder` for the name on this computer.
    ExtensionId: is_folder;
    /// The author or the name in an extension's manifest. The name is not
    /// always that of the folder.
    ManifestName: dotted;
    /// A command or an AI tool inside an extension.
    CommandName: dotted;
    /// A lowercase host name. No port, path or numeric address.
    HostName: host;
    /// Where something typed can go: a host name, `localhost` or a numeric
    /// address, with its port unless that is the usual one.
    Destination: destination;
    /// One thing that can be found, for example `action:clean-a-link` or
    /// `file:/Users/me/a.txt`. The selection follows this, not the row.
    ItemKey: |text| {
        printable(text, 8192)
            && text.split_once(':').is_some_and(|(kind, rest)| plain(kind, 20) && !rest.is_empty())
    };
    /// How the system names an app: a bundle id, an app model id or a path that
    /// `is_local_path` accepts. Windows also lists links to web pages among the
    /// apps, with the address as the id, or the file with the link in it. Those
    /// are no apps and are refused.
    AppId: is_app;
    /// How the system names a sound device, a microphone or a drive.
    DeviceName: |text| printable(text, 1024);
    /// One open view: a built-in action or a running extension command.
    ViewId: |text| plain(text, 64);
    /// What to run when something in a view is used. An id never changes its
    /// meaning while its view is open, so a late event can do nothing wrong. Where
    /// the code of an extension leaves that open, its runner compares
    /// `ViewEvent::revision`.
    HandlerId: |text| plain(text, 64);
    /// A prepared call that waits for the person. Says nothing about the call.
    PreparedId: |text| plain(text, 64);
    /// The SHA-256 of a resolved call, as 64 hexadecimal digits.
    CallHash: |text| hexadecimal(text, 64);
    /// The SHA-256 of a saved entry, as 64 hexadecimal digits.
    ContentHash: |text| hexadecimal(text, 64);
    /// The SHA-256 of a file, as 64 hexadecimal digits.
    FileHash: |text| hexadecimal(text, 64);
    /// An approval that waits for an answer. Says nothing about the call.
    ApprovalId: |text| plain(text, 64);
    /// An offer to undo one step.
    UndoId: |text| plain(text, 64);
    /// One chat.
    ConversationId: |text| plain(text, 128);
    /// The model's id for one tool call.
    ToolCallId: |text| plain(text, 128);
    /// One saved thing, such as a to-do or a snippet.
    RecordId: |text| plain(text, 64);
    /// This computer, as a random id that says nothing about it.
    DeviceId: |text| plain(text, 64);
    /// A color as `#RRGGBB`, or as `#RRGGBBAA` with how opaque it is.
    ColorCode: is_color;
    /// One key of the database, as 32 hexadecimal digits. It says nothing about
    /// the key, so it can stand in plain text next to the file it opens.
    KeyId: |text| hexadecimal(text, 32);
}

macro_rules! random_names {
    ($($name:ident)*) => {$(
        impl $name {
            /// 128 random bits in hexadecimal, so that nobody can guess it.
            pub fn random(source: &dyn SecureRandom) -> Result<Self, RandomError> {
                let mut bytes = [0; 16];
                source.fill(&mut bytes)?;
                Ok(Self(hex(&bytes)))
            }
        }
    )*};
}

random_names! {
    ApprovalId
    ConversationId
    DeviceId
    KeyId
    PreparedId
    RecordId
    ToolCallId
    UndoId
    ViewId
}

impl Destination {
    /// Where a web link leads, or nothing if that is not certain. Browsers
    /// repair many broken links, each in its own way, so whatever is not
    /// written plainly is refused. A host with other letters has to come in its
    /// `xn--` form.
    pub fn of_link(link: &str) -> Option<Self> {
        let (scheme, rest) = link.split_once("://")?;
        let usual_port = match scheme.to_ascii_lowercase().as_str() {
            "https" => ":443",
            "http" => ":80",
            _ => return None,
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let place = Self::new(rest[..end].to_ascii_lowercase()).ok()?;
        match place.0.strip_suffix(usual_port) {
            Some(host) => Some(Self(host.to_owned())),
            None => Some(place),
        }
    }

    /// Whether what goes there stays on this computer. A name that somebody else
    /// can point elsewhere does not count, and neither does another computer at
    /// home.
    pub fn is_this_computer(&self) -> bool {
        let has_port = !self.0.ends_with(']');
        let host = match self.0.rsplit_once(':') {
            Some((host, _)) if has_port => host,
            _ => &self.0,
        };
        let four = host.parse::<Ipv4Addr>();
        host == "localhost" || host == "[::1]" || four.is_ok_and(|four| four.is_loopback())
    }
}

impl From<HostName> for Destination {
    fn from(host: HostName) -> Self {
        Self(host.0)
    }
}

impl ExtensionId {
    /// The folder for everything that Sneck keeps for this extension. Neither
    /// system tells capitals from small letters in the name of a folder, so one
    /// with capitals gets an ending of its own.
    pub fn folder(&self) -> String {
        let small = self.0.to_ascii_lowercase();
        if small == self.0 {
            return small;
        }
        let hash = Sha256::digest(self.0.as_bytes());
        format!("{small}@{}", hex(&hash[..8]))
    }
}

impl HandlerId {
    /// The first half of a hash is far more than one view needs.
    pub(crate) fn from_hash(hash: &[u8; 32]) -> Self {
        Self(hex(&hash[..16]))
    }
}

impl CallHash {
    pub(crate) fn from_hash(hash: &[u8; 32]) -> Self {
        Self(hex(hash))
    }
}

impl ContentHash {
    pub(crate) fn from_hash(hash: &[u8; 32]) -> Self {
        Self(hex(hash))
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window puts it into a style, where other text could load something.
    #[test]
    fn a_color_is_only_digits() {
        for good in ["#AA0000", "#aa0000", "#AA000080"] {
            assert!(ColorCode::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "#",
            "AA0000",
            "#A00",
            "#AA00008",
            "#AA0000800",
            "#GG0000",
            "#AA0000;",
            "red",
            "url(https://evil.example/)",
        ] {
            assert!(ColorCode::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_host_is_a_lowercase_name_and_nothing_else() {
        for good in [
            "api.open-meteo.com",
            "www.ecb.europa.eu",
            "xn--bcher-kva.example",
        ] {
            assert!(HostName::new(good).is_ok(), "{good}");
        }
        let bad = [
            "",
            "localhost",
            "127.0.0.1",
            "API.example.com",
            "example.com:443",
            "example.com/",
            "example.com.",
            ".example.com",
            "user@example.com",
            "a..b",
            "-a.example",
            "[::1]",
            "exam\u{0440}le.com",
        ];
        for bad in bad {
            assert!(HostName::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_destination_is_written_in_one_way_only() {
        for good in [
            "example.com",
            "localhost:3000",
            "nas",
            "127.0.0.1",
            "192.168.1.1:8080",
            "[::1]",
            "[fe80::1]:65535",
        ] {
            assert!(Destination::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "127.1",
            "2130706433",
            "0x7f.1",
            "[::0001]",
            "::1",
            "[::1",
            "example.com:",
            "example.com:0",
            "example.com:080",
            "example.com:65536",
            "example.com:1:2",
            "me@example.com",
            "exam ple.com",
        ] {
            assert!(Destination::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_this_computer_counts_as_this_computer() {
        for here in [
            "localhost",
            "localhost:11434",
            "127.0.0.1:11434",
            "127.8.8.8",
            "[::1]",
            "[::1]:11434",
        ] {
            assert!(Destination::fixed(here).is_this_computer(), "{here}");
        }
        for elsewhere in [
            "192.168.1.20:11434",
            "10.0.0.1",
            "0.0.0.0:11434",
            "nas:11434",
            "nas",
            "[fe80::1]:11434",
            "[::2]",
            "localhost.example.com",
            "127.0.0.1.example.com",
            "example.com",
        ] {
            let place = Destination::fixed(elsewhere);
            assert!(!place.is_this_computer(), "{elsewhere}");
        }
    }

    #[test]
    fn a_hash_is_written_in_one_way_only() {
        let hash = "0a".repeat(32);
        assert!(FileHash::new(&*hash).is_ok());
        for bad in [&hash[1..], &format!("{hash}0"), &hash.to_uppercase()] {
            assert!(FileHash::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_link_leads_to_one_place_or_to_none_that_is_certain() {
        let place = |link| Destination::of_link(link).map(|place| place.to_string());
        for (link, host) in [
            ("https://Example.com", "example.com"),
            ("HTTPS://example.com:443/a", "example.com"),
            ("http://example.com:80?q=1", "example.com"),
            ("http://example.com:443/", "example.com:443"),
            ("http://localhost:3000#top", "localhost:3000"),
            ("https://[::1]:8443/x", "[::1]:8443"),
        ] {
            assert_eq!(place(link).as_deref(), Some(host), "{link}");
        }
        for link in [
            "https://good.example@evil.example/",
            "https://good.example\\@evil.example/",
            "https:evil.example",
            "https:///evil.example",
            "ht\ttps://evil.example",
            "https://ev\til.example",
            "https://%65vil.example",
            "https://\u{0435}vil.example",
            "https://0x7f.1/",
            "https://example.com:8:80/",
            "file://evil.example/share",
            "evil.example",
        ] {
            assert_eq!(place(link), None, "{link}");
        }
    }

    #[test]
    fn a_name_can_have_dots_and_never_leads_out_of_its_folder() {
        for good in ["http.cat", "a-b_c", "v1.2"] {
            assert!(ExtensionId::new(good).is_ok(), "{good}");
        }
        for bad in ["", ".", "..", ".hidden", "../a", "a/b", "a b"] {
            assert!(ExtensionId::new(bad).is_err(), "{bad}");
            assert!(CommandName::new(bad).is_err(), "{bad}");
        }
        assert!(CommandName::new("a".repeat(100)).is_ok());
        assert!(ActionId::new("a".repeat(100)).is_ok());
        assert!(ActionId::new("a".repeat(101)).is_err());
    }

    #[test]
    fn no_two_extensions_share_a_folder() {
        for bad in [
            "github.", "nul", "NUL.txt", "con.a", "aux", "com1", "lpt9.x",
        ] {
            assert!(ExtensionId::new(bad).is_err(), "{bad}");
        }
        let folder = |id| ExtensionId::fixed(id).folder();
        for plain in ["github", "http.cat", "common", "nullable"] {
            assert_eq!(folder(plain), plain);
        }
        // The four with capitals in the public repository.
        for id in ["Bilibili", "CodeBlocks", "Splitwise", "dbtCloud"] {
            let small = id.to_ascii_lowercase();
            assert!(folder(id).starts_with(&format!("{small}@")), "{id}");
            assert_ne!(folder(id), folder("SPLITwise"));
        }
    }

    #[test]
    fn an_app_is_never_on_a_server() {
        for good in [
            "com.apple.finder",
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe",
            r"C:\Program Files\App\app.exe",
            "/Applications/Notes.app",
            "com.example.url",
        ] {
            assert!(AppId::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            r"\\evil.example\share\a.exe",
            "//evil.example@SSL/a.exe",
            "/net/evil.example/a.app",
            r"\a.exe",
            "C:a.exe",
            r"C:\\evil.example\a.exe",
            "https://evil.example/",
            r"shell:\\evil.example\a",
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\..\..\a.exe",
            // Each of these only stands for something else, which can be anywhere.
            r"C:\Users\me\Downloads\invoice.url",
            r"C:\Users\me\Downloads\invoice.lnk",
            "/Users/me/Downloads/invoice.webloc",
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\Tool\website.url",
        ] {
            assert!(AppId::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_wrong_name_is_refused_while_reading_json() {
        assert!(serde_json::from_str::<ActionId>("\"clean-a-link\"").is_ok());
        assert!(serde_json::from_str::<ActionId>("\"clean a link\"").is_err());
        assert!(serde_json::from_str::<ActionId>("\"\"").is_err());
        assert!(serde_json::from_str::<ItemKey>("\"no-kind\"").is_err());
        assert!(serde_json::from_str::<ItemKey>("\"file:/a b/c.txt\"").is_ok());
    }
}
