use super::{Front, Later, unsupported_later};

/// No system confirms a paste, so the best answer is that the keys were sent to
/// the right app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteResult {
    /// The target was in front and got the keys.
    Sent,
    /// Nothing was sent. The text is on the clipboard, and the person presses
    /// the keys.
    LeftOnClipboard,
    /// Nothing was sent, because the clipboard no longer holds the text.
    ClipboardChanged,
}

pub trait Paste: Send + Sync {
    /// Brings the target back to the front, waits until no key is held and
    /// sends Command+V or Ctrl+V. Sends nothing if another window is in front.
    /// The clipboard has to hold the text already, and `clipboard` is the number
    /// that `Clipboard::write` returned for it. Another number means that
    /// something else would be pasted.
    fn paste<'a>(&'a self, _into: &'a Front, _clipboard: u64) -> Later<'a, PasteResult> {
        unsupported_later()
    }
}
