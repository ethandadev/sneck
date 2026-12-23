use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ViewError;
use crate::capability::is_local_path;
use crate::names::{AppId, ExtensionId};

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
/// The launcher answers only for sources that it has sent to that window.
pub const PICTURE_SCHEME: &str = "sneck-picture";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "from", rename_all = "kebab-case")]
pub enum PictureSource {
    /// A Lucide icon by its name.
    Icon {
        name: String,
    },
    /// A file that came with the extension, by its path inside the extension.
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
    /// extensions.
    Web {
        url: String,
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

impl Picture {
    pub(super) fn check(&self, may_load: bool) -> Result<(), ViewError> {
        let others = [&self.dark_source, &self.fallback];
        for source in others.into_iter().flatten().chain([&self.source]) {
            if !may_load && matches!(source, PictureSource::Web { .. }) {
                return Err(ViewError::PictureFromWeb);
            }
            if !source.is_well_placed() {
                return Err(ViewError::PictureElsewhere);
            }
        }
        Ok(())
    }
}

impl PictureSource {
    /// Windows connects to a server as soon as it is asked for a file there, so
    /// drawing a row would be enough. `AppId` refuses such a path itself.
    fn is_well_placed(&self) -> bool {
        match self {
            Self::File { path } | Self::FileIcon { path } => is_local_path(path),
            // Joined to the folder of the extension, it stays in there.
            Self::Asset { path, .. } => {
                !path.is_empty()
                    && !path.starts_with(['/', '\\'])
                    && !path.contains([':', '\0'])
                    && path.split(['/', '\\']).all(|part| part != "..")
            }
            _ => true,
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
            .filter(Self::is_well_placed)
    }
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
/// that it stays readable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[ts(optional_fields = nullable)]
pub enum Tint {
    Named {
        hue: Hue,
    },
    /// As `#RRGGBB`.
    Exact {
        light: String,
        dark: Option<String>,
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
        for bad in ["", "/", "/%", "/%2", "/%7Z", "/etc/passwd", server] {
            assert_eq!(PictureSource::from_path(bad), None, "{bad}");
        }
    }
}
