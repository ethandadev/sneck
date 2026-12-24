//! Action 16: Hash text or a file.

use std::borrow::Cow;
use std::fmt;
use std::ops::ControlFlow;
use std::time::SystemTime;

use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use thiserror::Error;

use super::a014_decode_a_jwt::is_invisible;

/// The most bytes hashed between two looks at whether to stop.
const PIECE: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    Sha256,
    Sha512,
    Sha1,
    Md5,
}

impl Algorithm {
    /// In the order they are shown.
    pub const ALL: [Self; 4] = [Self::Sha256, Self::Sha512, Self::Sha1, Self::Md5];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sha256 => "SHA-256",
            Self::Sha512 => "SHA-512",
            Self::Sha1 => "SHA-1",
            Self::Md5 => "MD5",
        }
    }

    /// The mark to show beside the hash. Two different files can be made to have
    /// the same SHA-1 or MD5 hash.
    pub fn warning(self) -> Option<&'static str> {
        match self {
            Self::Sha256 | Self::Sha512 => None,
            Self::Sha1 | Self::Md5 => Some("Unsafe for security"),
        }
    }
}

/// The hashes as lowercase hexadecimal, and how many bytes they cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashes {
    pub bytes: u64,
    sha256: String,
    sha512: String,
    sha1: String,
    md5: String,
}

impl Hashes {
    pub fn get(&self, algorithm: Algorithm) -> &str {
        match algorithm {
            Algorithm::Sha256 => &self.sha256,
            Algorithm::Sha512 => &self.sha512,
            Algorithm::Sha1 => &self.sha1,
            Algorithm::Md5 => &self.md5,
        }
    }

    /// Checks a hash that was typed or pasted. Its length says which algorithm it
    /// is for. Spaces and other invisible characters around it are ignored. An empty
    /// field gives `None`.
    pub fn compare(&self, expected: &str) -> Option<Comparison> {
        let expected = expected.trim_matches(is_invisible);
        if expected.is_empty() {
            return None;
        }
        let algorithm = Algorithm::ALL
            .into_iter()
            .find(|&algorithm| self.get(algorithm).len() == expected.len())
            .filter(|_| expected.bytes().all(|byte| byte.is_ascii_hexdigit()));
        Some(match algorithm {
            None => Comparison::NotAHash,
            Some(algorithm) if self.get(algorithm).eq_ignore_ascii_case(expected) => {
                Comparison::Same(algorithm)
            }
            Some(algorithm) => Comparison::Different(algorithm),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Same(Algorithm),
    Different(Algorithm),
    NotAHash,
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Same(algorithm) => write!(f, "Same as the {} hash", algorithm.name()),
            Self::Different(algorithm) => {
                write!(f, "Different from the {} hash", algorithm.name())
            }
            Self::NotAHash => f.write_str("Not a SHA-256, SHA-512, SHA-1 or MD5 hash"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HashError {
    #[error("Type some text or choose a file first.")]
    Nothing,
    #[error("Choose one file at a time.")]
    SeveralFiles,
    #[error("This is a folder. Choose a file inside it.")]
    Folder,
    #[error("A Mac app is a folder, so it has no hash of its own. Choose a file inside it.")]
    MacApp,
    #[error("This is not a regular file. Choose a document, a download or another normal file.")]
    NotARegularFile,
    #[error("Download this file first. Only its name is on this computer.")]
    OnlineOnly,
    #[error("This file is in use by another program. Close it there and try again.")]
    InUse,
    #[error("This computer does not let you read this file. Check its permissions.")]
    AccessDenied,
    #[error("This file is no longer there. Choose it again.")]
    Missing,
    #[error("This file could not be read to the end. Check its drive and try again.")]
    ReadFailed,
    #[error("This file changed while it was read. Try again when nothing is writing to it.")]
    Changed,
    #[error("Stopped before the end, so there is no hash.")]
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

/// Called with the progress before the first byte and after each piece. Return
/// `Break` to stop.
pub type Watch<'a> = &'a mut dyn FnMut(Progress) -> ControlFlow<()>;

/// What the clipboard or a selection offers to hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject<'a, F> {
    File(&'a F),
    Text(&'a str),
}

/// Prefers a file, because a copied file often comes with its name as text.
pub fn choose_subject<'a, F>(
    files: &'a [F],
    text: Option<&'a str>,
) -> Result<Subject<'a, F>, HashError> {
    match (files, text) {
        ([file], _) => Ok(Subject::File(file)),
        ([], Some(text)) => Ok(Subject::Text(text)),
        ([], None) => Err(HashError::Nothing),
        _ => Err(HashError::SeveralFiles),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

/// The line endings found in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEndings {
    None,
    Lf,
    CrLf,
    /// A carriage return alone, as on very old Macs.
    Cr,
    Mixed,
}

impl LineEndings {
    pub fn of(text: &str) -> Self {
        let mut found = Self::None;
        let mut bytes = text.bytes().peekable();
        while let Some(byte) = bytes.next() {
            let ending = match byte {
                b'\n' => Self::Lf,
                b'\r' if bytes.next_if_eq(&b'\n').is_some() => Self::CrLf,
                b'\r' => Self::Cr,
                _ => continue,
            };
            if found == Self::None {
                found = ending;
            } else if found != ending {
                return Self::Mixed;
            }
        }
        found
    }
}

impl fmt::Display for LineEndings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "No line breaks",
            Self::Lf => "LF line endings",
            Self::CrLf => "CRLF line endings",
            Self::Cr => "CR line endings",
            Self::Mixed => "Mixed line endings",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHashes {
    pub hashes: Hashes,
    /// As typed or copied, before any change to `convert_to`.
    pub line_endings: LineEndings,
}

/// Hashes the text as UTF-8, exactly as given unless `convert_to` is set.
pub fn hash_text(
    text: &str,
    convert_to: Option<LineEnding>,
    watch: Watch,
) -> Result<TextHashes, HashError> {
    let line_endings = LineEndings::of(text);
    let text = match convert_to {
        None => Cow::Borrowed(text),
        Some(ending) => convert(text, line_endings, ending),
    };
    let hashes = hash([Ok(text.as_bytes())], text.len() as u64, watch)?;
    Ok(TextHashes {
        hashes,
        line_endings,
    })
}

fn convert(text: &str, found: LineEndings, ending: LineEnding) -> Cow<'_, str> {
    match (found, ending) {
        (LineEndings::None, _)
        | (LineEndings::Lf, LineEnding::Lf)
        | (LineEndings::CrLf, LineEnding::CrLf) => return Cow::Borrowed(text),
        _ => {}
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    Cow::Owned(match ending {
        LineEnding::Lf => text,
        LineEnding::CrLf => text.replace('\n', "\r\n"),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Regular,
    Folder,
    /// A folder that macOS shows as one app.
    MacApp,
    /// A pipe, a device, a socket or anything else that is not a file.
    Other,
}

/// What the system says about a file without opening it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFacts {
    pub kind: FileKind,
    /// In bytes.
    pub size: u64,
    /// `None` if the drive does not keep it.
    pub modified: Option<SystemTime>,
    /// Kept by iCloud Drive, OneDrive or a similar service and not downloaded.
    pub online_only: bool,
}

/// Hashes a file from its content in chunks of any size.
///
/// The first chunk is only asked for if `before` allows it, so an online-only
/// file is never opened. An empty chunk is the end. More bytes than `before.size`
/// end the work, so a file that keeps growing cannot run forever. `after` gets
/// the facts again once everything is read.
pub fn hash_file<C: AsRef<[u8]>>(
    before: &FileFacts,
    chunks: impl IntoIterator<Item = Result<C, HashError>>,
    after: impl FnOnce() -> Result<FileFacts, HashError>,
    watch: Watch,
) -> Result<Hashes, HashError> {
    match before.kind {
        FileKind::Regular => {}
        FileKind::Folder => return Err(HashError::Folder),
        FileKind::MacApp => return Err(HashError::MacApp),
        FileKind::Other => return Err(HashError::NotARegularFile),
    }
    if before.online_only {
        return Err(HashError::OnlineOnly);
    }
    let hashes = hash(chunks, before.size, watch)?;
    let after = after()?;
    let same =
        after.kind == before.kind && after.size == before.size && after.modified == before.modified;
    if same {
        Ok(hashes)
    } else {
        Err(HashError::Changed)
    }
}

/// Fails with `Changed` unless the chunks hold exactly `total` bytes.
fn hash<C: AsRef<[u8]>>(
    chunks: impl IntoIterator<Item = Result<C, HashError>>,
    total: u64,
    watch: Watch,
) -> Result<Hashes, HashError> {
    let mut look = |done| match watch(Progress { done, total }) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(HashError::Stopped),
    };
    let mut sha256 = Sha256::new();
    let mut sha512 = Sha512::new();
    let mut sha1 = Sha1::new();
    let mut md5 = Md5::new();
    let mut done = 0;

    look(done)?;
    for chunk in chunks {
        let chunk = chunk?;
        let chunk = chunk.as_ref();
        if chunk.is_empty() {
            break;
        }
        if chunk.len() as u64 > total - done {
            return Err(HashError::Changed);
        }
        for piece in chunk.chunks(PIECE) {
            sha256.update(piece);
            sha512.update(piece);
            sha1.update(piece);
            md5.update(piece);
            done += piece.len() as u64;
            look(done)?;
        }
    }
    if done != total {
        return Err(HashError::Changed);
    }
    Ok(Hashes {
        bytes: done,
        sha256: hex(&sha256.finalize()),
        sha512: hex(&sha512.finalize()),
        sha1: hex(&sha1.finalize()),
        md5: hex(&md5.finalize()),
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests;
