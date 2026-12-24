use super::{Later, unsupported_later};
use crate::action::{Target, TargetKind};
use crate::value::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    /// The full path, with links not followed.
    pub path: String,
    pub name: String,
    pub kind: FileKind,
    /// The drive and the number of the file on it. Two paths with the same id
    /// are one file. Nothing if the drive has no such numbers.
    pub id: Option<String>,
    /// How many paths lead to this same file.
    pub links: u32,
    /// Where a link leads, as it is written in the link. Nothing for a link that
    /// does not tell, and for everything else.
    pub leads_to: Option<String>,
    /// A folder that the system shows as one file, such as a Mac app.
    pub package: bool,
    pub bytes: u64,
    /// The space it really takes, which is less for a file kept in the cloud.
    pub disk_bytes: u64,
    pub changed_at: Timestamp,
    /// Only its name is here. Reading it would download it.
    pub cloud_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    File,
    Folder,
    Link,
    /// A pipe, a device or a socket. It is never read, because that may never
    /// end.
    Other,
}

impl FileInfo {
    /// A folder comes without its time, because that moves with every file that
    /// is added to it or taken away. A call that needs the content of a folder to
    /// stay the same adds a fact about it.
    pub fn target(&self) -> Target {
        let kind = match self.kind {
            FileKind::Folder => TargetKind::Folder,
            FileKind::File | FileKind::Link | FileKind::Other => TargetKind::File,
        };
        let mut target = Target::new(kind, &self.path, &self.name);
        if self.kind != FileKind::Folder {
            target = target
                .fact("changed_at", self.changed_at)
                .fact("bytes", self.bytes);
        }
        if let Some(id) = &self.id {
            target = target.fact("id", id.as_str());
        }
        if self.kind == FileKind::Link || self.leads_to.is_some() {
            target = target.fact("leads_to", self.leads_to.as_deref().unwrap_or_default());
        }
        target
    }
}

/// Whether this is a full path that no part of the system turns into a
/// connection: `/a/b` or `C:\a\b`, without empty parts, `.` and `..`.
///
/// Windows connects to a server, and sends the person's sign-in to it, as soon
/// as somebody asks about a path that starts with two slashes. A Mac does so
/// for anything below `/net`. Nothing here knows which drive a Mac started from,
/// so a folder `net` right on any other drive is refused too.
pub fn is_local_path(path: &str) -> bool {
    let (on_a_mac, rest) = match path.as_bytes() {
        [b'/', ..] => (true, &path[1..]),
        [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic() => (false, &path[3..]),
        _ => return false,
    };
    let mut parts: Vec<_> = rest.split(['/', '\\']).collect();
    if parts.last() == Some(&"") {
        parts.pop();
    }
    let is_plain = !path.contains('\0') && !parts.iter().any(|part| ["", ".", ".."].contains(part));
    let is_here = match on_a_mac {
        // `/.vol` and the like are other names for any place at all.
        true => !rest.starts_with('.') && !is_below_net(&parts),
        false => !rest.contains(':'),
    };
    is_plain && is_here
}

/// Finds `/net` on a Mac also behind the other names of the drive it started
/// from. Capitals settle more than one spelling, such as the long s.
fn is_below_net(parts: &[&str]) -> bool {
    let is = |part: &str, name| part.to_uppercase() == name;
    match parts {
        [system, volumes, data, rest @ ..]
            if is(system, "SYSTEM") && is(volumes, "VOLUMES") && is(data, "DATA") =>
        {
            is_below_net(rest)
        }
        [volumes, _, rest @ ..] if is(volumes, "VOLUMES") => is_below_net(rest),
        [first, ..] => is(first, "NET"),
        [] => false,
    }
}

/// Whether this file only stands for something else, such as a web page, a
/// script or a folder on a server. Nobody sees where it leads before it opens,
/// so a row that opens one says `Reach::Unseen`, and a step of a model opens
/// none.
///
/// The same goes for every `FileKind::Link`, whatever its name, because the place
/// where it leads can be another one of these. To open what is there, ask for the
/// info of that place and name it instead.
pub fn is_link_file(path: &str) -> bool {
    const KNOWN: [&str; 9] = [
        "appref-ms",
        "desktop",
        "library-ms",
        "lnk",
        "scf",
        "search-ms",
        "searchconnector-ms",
        "url",
        "website",
    ];
    // Windows drops dots and spaces at the end of a name.
    let path = path.trim_end_matches(['.', ' ', '/', '\\']);
    let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
    let ending = ending.to_ascii_lowercase();
    // A Mac has one for each kind of address: webloc, inetloc, fileloc, afploc.
    KNOWN.contains(&ending.as_str()) || ending.ends_with("loc")
}

/// How a name starts that a file has only for a moment, for example while two
/// files swap their names.
pub const MOMENT_NAME: &str = "sneck-rename-";

/// Whether a call that renames the file at `path` may give it this name first,
/// although the card does not show it: `MOMENT_NAME`, then letters, digits and
/// `-`, and then the ending that the file has already, or none.
///
/// The operation gives it its real name in the same run. It saves both names
/// before, so that `at_start` can repair what a crash left behind.
pub fn is_moment_name(name: &str, path: &str) -> bool {
    name.strip_prefix(MOMENT_NAME).is_some_and(|rest| {
        let (number, ending) = rest.split_at(rest.find('.').unwrap_or(rest.len()));
        let is_plain = |one: u8| one.is_ascii_alphanumeric() || one == b'-';
        !number.is_empty() && number.bytes().all(is_plain) && path.ends_with(ending)
    })
}

/// Files by their full path.
///
/// - No method follows a path that `is_local_path` refuses. The guard holds every
///   operation to that too, in every method that takes a path.
/// - None downloads anything. For a file that is only in the cloud, `read` answers
///   `Blocked`, and so does `info` if it cannot tell without a download.
/// - Nothing here ever replaces a file. If the name is taken, the answer is
///   `Blocked`.
/// - A method that takes a `FileInfo` compares the id, kind, size and time once
///   more, right before it does something, and answers `Blocked` if this is no
///   longer the same file.
pub trait Files: Send + Sync {
    /// Nothing if there is no such file.
    fn info<'a>(&'a self, _path: &'a str) -> Later<'a, Option<FileInfo>> {
        unsupported_later()
    }

    /// What is directly in a folder.
    fn list<'a>(&'a self, _folder: &'a str) -> Later<'a, Vec<FileInfo>> {
        unsupported_later()
    }

    /// Up to `longest` bytes from `start`. Fewer means that the file ended.
    /// Only for `FileKind::File`. To read what a link leads to, ask for the
    /// info of that place first, so that it is named.
    fn read<'a>(&'a self, _file: &'a FileInfo, _start: u64, _longest: u32) -> Later<'a, Vec<u8>> {
        unsupported_later()
    }

    /// Makes a new file and writes it completely, or leaves nothing behind.
    fn create<'a>(&'a self, _path: &'a str, _contents: &'a [u8]) -> Later<'a, FileInfo> {
        unsupported_later()
    }

    /// Adds to the end of a file and touches nothing before it.
    fn append<'a>(&'a self, _file: &'a FileInfo, _contents: &'a [u8]) -> Later<'a, FileInfo> {
        unsupported_later()
    }

    /// Takes away what `append` added. Refuses if the file does not end with
    /// exactly these bytes.
    fn cut_end<'a>(&'a self, _file: &'a FileInfo, _ending: &'a [u8]) -> Later<'a, FileInfo> {
        unsupported_later()
    }

    /// Renames a file within its folder. The call has it as `Target::renamed` with
    /// this name, or this is a `MOMENT_NAME` before that. A file that the call
    /// itself made gets the name whose full path the call has as a target.
    fn rename<'a>(&'a self, _file: &'a FileInfo, _name: &'a str) -> Later<'a, FileInfo> {
        unsupported_later()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_opens_a_connection_is_not_local() {
        for good in [
            "/Users/me/a b.txt",
            "/network/a",
            "/",
            r"C:\Users\me\a.txt",
            "D:/x",
            "E:\\",
            "/Users/me/folder/",
            "/Users/me/net/a",
            "/Volumes/Backup/a",
            "/System/Volumes/Data/Users/me",
            "/Volumes/Backup/.Trashes/501/a",
        ] {
            assert!(is_local_path(good), "{good}");
        }
        for bad in [
            "",
            "a.txt",
            "a/../../b",
            "/a/../b",
            "/./net/evil.example/x",
            "/net/evil.example/x",
            "/NET/evil.example/x",
            "/net",
            "//",
            "/a//b",
            "/System/Volumes/Data/net/evil.example/x",
            "/System/Volumes/Data//net/evil.example/x",
            "/System//Volumes/Data/net/evil.example/x",
            "/Volumes/Macintosh HD/net/evil.example/x",
            "/Volumes/Macintosh HD/System/Volumes/Data/net/evil.example/x",
            "/system/Volumes/data/Volumes/a/NET",
            "/Sy\u{17f}tem/Volume\u{17f}/Data/net/evil.example/x",
            "/.vol/1234/2/net/evil.example/x",
            "/.nofollow/net/evil.example/x",
            "//evil.example@SSL/x",
            r"\\evil.example\share\x",
            r"\/evil.example\x",
            r"\\?\UNC\evil.example\x",
            r"\??\UNC\evil.example\x",
            r"\x",
            "C:x",
            "C:",
            r"C:\\evil.example\x",
            r"C:\a.txt:hidden",
            "/a\0b",
        ] {
            assert!(!is_local_path(bad), "{bad}");
        }
    }

    #[test]
    fn a_file_that_stands_for_something_else_is_known_by_its_ending() {
        for link in [
            "/a/invoice.url",
            "/a/invoice.webloc",
            "/a/invoice.INETLOC",
            "/a/invoice.fileloc",
            r"C:\a\invoice.lnk",
            r"C:\a\invoice.pdf.lnk",
            r"C:\a\invoice.url. .",
            r"C:\a\invoice.search-ms",
            r"C:\a\invoice.library-ms",
            r"C:\a\invoice.scf",
            "/a/tool.desktop",
        ] {
            assert!(is_link_file(link), "{link}");
        }
        for file in [
            "/a/url",
            "/a/invoice.pdf",
            "/a.url/invoice.txt",
            "/a/x.lnk.txt",
        ] {
            assert!(!is_link_file(file), "{file}");
        }
    }

    /// Nobody sees such a name before, so it says nothing else, and it never gives
    /// a file another ending.
    #[test]
    fn a_name_for_a_moment_is_only_that() {
        for (name, path, fits) in [
            ("sneck-rename-1.txt", "/a/b.txt", true),
            ("sneck-rename-1a-2B.txt", r"C:\a\b.txt", true),
            ("sneck-rename-1.tar.gz", "/a/b.tar.gz", true),
            ("sneck-rename-1.gz", "/a/b.tar.gz", true),
            ("sneck-rename-1", "/a/b", true),
            ("sneck-rename-1", "/a/b.txt", true),
            ("sneck-rename-1.command", "/a/b.txt", false),
            ("sneck-rename-1.TXT", "/a/b.txt", false),
            ("sneck-rename-", "/a/b.txt", false),
            ("sneck-rename-.txt", "/a/b.txt", false),
            ("sneck-rename-invoice from Ada.txt", "/a/b.txt", false),
            ("sneck-rename-\u{e4}.txt", "/a/b.txt", false),
            ("sneck-rename-1:a.txt", "/a/b.txt", false),
            ("Sneck-rename-1.txt", "/a/b.txt", false),
            ("rename-1.txt", "/a/b.txt", false),
            ("b.txt", "/a/b.txt", false),
        ] {
            assert_eq!(is_moment_name(name, path), fits, "{name} for {path}");
        }
    }

    #[test]
    fn a_target_says_where_a_link_leads_and_which_file_it_is() {
        let info = |id: &str, place: &str| FileInfo {
            path: "/a/n".into(),
            name: "n".into(),
            kind: FileKind::Link,
            id: Some(id.into()),
            links: 1,
            leads_to: Some(place.into()),
            package: false,
            bytes: 4,
            disk_bytes: 0,
            changed_at: Timestamp(5),
            cloud_only: false,
        };
        let changes =
            |now: FileInfo| crate::action::compare(&[info("1", "/b").target()], &[now.target()]);
        assert!(changes(info("1", "/b")).is_empty());
        assert_eq!(changes(info("1", "/etc/passwd")).len(), 1);
        assert_eq!(
            changes(info("2", "/b")).len(),
            1,
            "another file took its place"
        );
        let folder = |time| FileInfo {
            kind: FileKind::Folder,
            changed_at: Timestamp(time),
            ..info("1", "/b")
        };
        assert_eq!(folder(5).target(), folder(6).target());
    }
}
