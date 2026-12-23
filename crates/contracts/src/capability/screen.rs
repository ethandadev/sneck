use super::{Later, Rect, Screen, unsupported_later};

#[derive(Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha, one byte each, in sRGB, row by row.
    pub pixels: Vec<u8>,
}

/// Leaves the pixels out, because this text can end up in a log.
impl std::fmt::Debug for Bitmap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Bitmap({} x {})", self.width, self.height)
    }
}

/// What the person picked, or nothing after Esc.
pub type Picked<T> = Option<T>;

/// A color in sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickedColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    /// The screen showed a color that sRGB does not have, so this is the
    /// nearest one.
    pub clamped: bool,
}

pub trait ScreenCapture: Send + Sync {
    /// Every screen at its full number of pixels.
    fn all_screens(&self) -> Later<'_, Vec<(Screen, Bitmap)>> {
        unsupported_later()
    }

    /// Lets the person drag over an area. Has the keyboard until then.
    fn pick_area(&self) -> Later<'_, Picked<(Rect, Bitmap)>> {
        unsupported_later()
    }

    /// Lets the person click a pixel.
    fn pick_color(&self) -> Later<'_, Picked<PickedColor>> {
        unsupported_later()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecognizedText {
    pub text: String,
    /// The language pack that is missing, such as "Language.OCR for en-US". Only
    /// Latin letters were read then.
    pub missing_language: Option<String>,
}

pub trait TextRecognition: Send + Sync {
    /// Runs on this computer only. An empty text means that none was found.
    fn recognize<'a>(&'a self, _image: &'a Bitmap) -> Later<'a, RecognizedText> {
        unsupported_later()
    }
}
