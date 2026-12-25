use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ViewError, ViewOwner};
use crate::capability::is_local_path;
use crate::names::{AppId, ColorCode, Destination, ExtensionId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Picture {
    pub source: PictureSource,
    /// Used instead with the dark theme.
    pub dark_source: Option<PictureSource>,
    /// Used when the source cannot be loaded.
    pub fallback: Option<PictureSource>,
    /// Colors a picture of one color.
    pub tint: Option<Tint>,
    pub shape: PictureShape,
}

/// Where a window loads a picture that only the launcher can read: a `file`, a
/// `file-icon`, an `app-icon`, an `asset` or one from the `web`. The path is the
/// source as JSON, percent-encoded, which in a window is
/// `convertFileSrc(JSON.stringify(source), PICTURE_SCHEME)`.
///
/// The launcher answers only for sources that it has sent to that window. For a
/// view, `View::shows` knows them.
///
/// Markdown uses the same scheme with a number for its path, which says which of
/// `Detail::pictures` stands there. Such an address is never loaded.
pub const PICTURE_SCHEME: &str = "sneck-picture";

/// In bytes, for one picture inside a message.
pub const LARGEST_PICTURE: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "from", rename_all = "kebab-case")]
pub enum PictureSource {
    /// A Lucide icon by its name.
    Icon {
        name: String,
    },
    /// A file that came with the extension, by its path from the folder of the
    /// extension, with forward slashes, such as `assets/icon.png`.
    Asset {
        extension: ExtensionId,
        path: String,
    },
    /// A picture on this computer, by its full path.
    File {
        path: String,
    },
    /// The icon the system uses for a file.
    FileIcon {
        path: String,
    },
    AppIcon {
        app: AppId,
    },
    /// The launcher fetches it. The interface never loads it by itself. Only for
    /// extensions, and only with an address that `Destination::of_link` knows.
    Web {
        url: String,
    },
    /// A small picture inside the message itself. A window draws it with an
    /// image element and never puts it into its page, because an SVG can hold
    /// more than a picture.
    Data {
        media_type: PictureType,
        /// With the padding at its end and without spaces. The picture has at
        /// most `LARGEST_PICTURE` bytes. A larger one goes into a file.
        base64: String,
    },
    /// Mostly a single emoji.
    Text {
        text: String,
    },
    /// One of our own drawings.
    Drawing {
        name: String,
    },
    /// A plain area of one color.
    Swatch {
        color: Tint,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum PictureType {
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/webp")]
    Webp,
    #[serde(rename = "image/gif")]
    Gif,
    #[serde(rename = "image/svg+xml")]
    Svg,
}

impl Picture {
    pub(super) fn sources(&self) -> impl Iterator<Item = &PictureSource> {
        let others = [&self.dark_source, &self.fallback];
        others.into_iter().flatten().chain([&self.source])
    }
}

impl PictureSource {
    /// Whether this owner of a view may show it.
    pub(super) fn check_for(&self, owner: &ViewOwner) -> Result<(), ViewError> {
        let own = match owner {
            ViewOwner::Extension { extension, .. } => Some(extension),
            ViewOwner::Action { .. } => None,
        };
        match self {
            Self::Web { .. } if own.is_none() => Err(ViewError::PictureFromWeb),
            Self::Asset { extension, .. } if own != Some(extension) => {
                Err(ViewError::PictureOfAnother)
            }
            _ => self.check(),
        }
    }

    /// What holds for every owner.
    ///
    /// Windows connects to a server as soon as it is asked for a file there, so
    /// drawing a row would be enough. `AppId` refuses such a path itself.
    pub(super) fn check(&self) -> Result<(), ViewError> {
        let is_well_placed = match self {
            Self::File { path } | Self::FileIcon { path } => is_local_path(path),
            // Joined to the folder of the extension, it stays in there.
            Self::Asset { path, .. } => {
                !path.is_empty()
                    && !path.starts_with(['/', '\\'])
                    && !path.contains([':', '\0'])
                    && path.split(['/', '\\']).all(|part| part != "..")
            }
            // More letters than in a link, because nobody reads this address. What
            // follows the host cannot lead to another one.
            Self::Web { url } => Destination::of_link(url).is_some(),
            Self::Data { base64, .. } => {
                return match decoded_length(base64) {
                    Some(0..=LARGEST_PICTURE) => Ok(()),
                    _ => Err(ViewError::PictureData),
                };
            }
            _ => true,
        };
        if is_well_placed {
            Ok(())
        } else {
            Err(ViewError::PictureElsewhere)
        }
    }

    /// Reads the path of an address with `PICTURE_SCHEME`. Nothing for a file
    /// that `View::apply` would refuse too.
    pub fn from_path(path: &str) -> Option<Self> {
        let mut encoded = path.strip_prefix('/')?.bytes();
        let mut json = Vec::with_capacity(path.len());
        while let Some(byte) = encoded.next() {
            json.push(match byte {
                b'%' => {
                    let mut digit = || char::from(encoded.next()?).to_digit(16);
                    u8::try_from(digit()? * 16 + digit()?).ok()?
                }
                other => other,
            });
        }
        serde_json::from_slice(&json)
            .ok()
            .filter(|source: &Self| source.check().is_ok())
    }
}

/// How many bytes this stands for, or nothing if it is no base64.
fn decoded_length(base64: &str) -> Option<usize> {
    let digits = base64.trim_end_matches('=');
    let padding = base64.len() - digits.len();
    let is_digit = |one: u8| one.is_ascii_alphanumeric() || b"+/".contains(&one);
    let is_base64 = base64.len().is_multiple_of(4) && padding <= 2 && digits.bytes().all(is_digit);
    is_base64.then(|| base64.len() / 4 * 3 - padding)
}

impl From<PictureSource> for Picture {
    fn from(source: PictureSource) -> Self {
        Self {
            source,
            dark_source: None,
            fallback: None,
            tint: None,
            shape: PictureShape::Plain,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PictureShape {
    Plain,
    Circle,
    Rounded,
}

/// A color that an extension or an action asks for. The interface makes sure
/// that it stays readable, so it may draw a text darker, lighter or less
/// transparent than this. Nobody can turn that off, also not an extension that
/// asks for a color exactly as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[ts(optional_fields = nullable)]
pub enum Tint {
    Named {
        hue: Hue,
    },
    Exact {
        light: ColorCode,
        /// Used instead with the dark theme.
        dark: Option<ColorCode>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Hue {
    Primary,
    Secondary,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Magenta,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_a_picture_is_read_as_a_window_writes_it() {
        // Written by JavaScript, as the comment on `PICTURE_SCHEME` says.
        let path = "/%7B%22from%22%3A%22file%22%2C%22path%22%3A%22%2Ftmp%2F%5C%22%C3%A4%20%F0%9F%98%80%25.png%22%7D";
        let source = PictureSource::File {
            path: "/tmp/\"\u{e4} \u{1F600}%.png".to_owned(),
        };
        assert_eq!(PictureSource::from_path(path), Some(source));
        let server = "/%7B%22from%22%3A%22file%22%2C%22path%22%3A%22%2F%2Fevil.example%2Fa%22%7D";
        let no_slash = &path[1..];
        let by_link =
            "/%7B%22from%22%3A%22web%22%2C%22url%22%3A%22file%3A%2F%2Fevil.example%2Fa%22%7D";
        // The last one is how Markdown names a picture.
        for bad in [
            "",
            "/",
            "/%",
            "/%2",
            "/%7Z",
            "/etc/passwd",
            server,
            no_slash,
            by_link,
            "/0",
        ] {
            assert_eq!(PictureSource::from_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn base64_says_how_long_it_is() {
        for (text, length) in [
            ("", Some(0)),
            ("QQ==", Some(1)),
            ("QUI=", Some(2)),
            ("QUJD", Some(3)),
            ("+/+/", Some(3)),
            ("QQ", None),
            ("QQ=", None),
            ("Q===", None),
            ("====", None),
            ("QQ==QUJD", None),
            ("QU D", None),
            ("QU-_", None),
            ("\"/>x", None),
        ] {
            assert_eq!(decoded_length(text), length, "{text}");
        }
    }
}
