//! What the window of the launcher stands on.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObjectProtocol};
use objc2::{ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSAutoresizingMaskOptions, NSColor, NSFont, NSGlassEffectView, NSGlassEffectViewStyle,
    NSTextField, NSView, NSWindow, NSWindowOrderingMode, NSWorkspace,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_web_kit::WKWebView;
use serde::Serialize;

/// The corners of the window. The page has the same number in glass.css.
pub const ROUND: f64 = 28.0;

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Regular,
    Clear,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Beside the web view and below it.
    Below,
    /// Around the web view, the way Apple advises.
    Around,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Glass {
    pub style: Style,
    /// How strong the color of the tint is. 0 sets no tint at all.
    pub tint: f64,
    pub place: Place,
}

/// `None` is the solid ground, which the page paints.
pub type Ground = Option<Glass>;

/// Whether the product would use glass now, if the person wants it.
pub fn is_allowed() -> bool {
    // A look-up by name. Touching the class on macOS 15 would end the program.
    AnyClass::get(c"NSGlassEffectView").is_some()
        && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

/// Views that lie in the window at the moment. Only the main thread has them.
#[derive(Default)]
struct Held {
    ground: Option<Retained<NSGlassEffectView>>,
    pieces: Vec<Retained<NSGlassEffectView>>,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::default();
}

fn color(theme: Theme, share: f64) -> Retained<NSColor> {
    let [red, green, blue] = match theme {
        Theme::Light => [247.0, 250.0, 251.0],
        Theme::Dark => [8.0, 17.0, 19.0],
    };
    NSColor::colorWithSRGBRed_green_blue_alpha(red / 255.0, green / 255.0, blue / 255.0, share)
}

fn stretches() -> NSAutoresizingMaskOptions {
    NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable
}

/// The window paints nothing itself, so that whatever lies in it decides.
pub fn clear(window: &NSWindow) {
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(true);
}

pub fn set(window: &NSWindow, theme: Theme, ground: Ground) {
    // SAFETY: Two constant names that AppKit has had since macOS 10.14.
    let name = unsafe {
        match theme {
            Theme::Light => NSAppearanceNameAqua,
            Theme::Dark => NSAppearanceNameDarkAqua,
        }
    };
    window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
    let Some(content) = window.contentView() else {
        return;
    };
    HELD.with_borrow_mut(|held| {
        let Some(wanted) = ground else {
            if let Some(old) = held.ground.take() {
                old.removeFromSuperview();
            }
            window.invalidateShadow();
            return;
        };
        let glass = held
            .ground
            .take()
            .unwrap_or_else(|| add(&content, wanted.place));
        glass.setStyle(match wanted.style {
            Style::Regular => NSGlassEffectViewStyle::Regular,
            Style::Clear => NSGlassEffectViewStyle::Clear,
        });
        let tint = (wanted.tint > 0.0).then(|| color(theme, wanted.tint));
        glass.setTintColor(tint.as_deref());
        held.ground = Some(glass);
        window.invalidateShadow();
    });
}

fn add(content: &NSView, place: Place) -> Retained<NSGlassEffectView> {
    let mtm = MainThreadMarker::from(content);
    let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), content.bounds());
    glass.setCornerRadius(ROUND);
    glass.setClipsToBounds(true);
    glass.setAutoresizingMask(stretches());
    if place == Place::Around
        && let Some(page) = page_in(content)
    {
        glass.setContentView(Some(&page));
    }
    content.addSubview_positioned_relativeTo(&glass, NSWindowOrderingMode::Below, None);
    glass
}

fn page_in(content: &NSView) -> Option<Retained<NSView>> {
    content
        .subviews()
        .iter()
        .find(|view| view.isKindOfClass(WKWebView::class()))
}

/// Two pieces of glass with native text, above the web view.
pub fn set_pieces(window: &NSWindow, shown: bool) {
    let mtm = MainThreadMarker::from(window);
    let Some(content) = window.contentView() else {
        return;
    };
    HELD.with_borrow_mut(|held| {
        for old in held.pieces.drain(..) {
            old.removeFromSuperview();
        }
        if !shown {
            return;
        }
        let (gap, high, line) = (12.0, 40.0, 52.0);
        let wide = 188.0;
        let right = content.bounds().size.width - line - gap - wide;
        for (left, wide, words) in [
            (gap, high, "\u{2022}\u{2022}\u{2022}"),
            (right, wide, "Open, Enter    More, Tab"),
        ] {
            // The view that wry makes counts from the bottom, as AppKit does.
            let top = if content.isFlipped() {
                content.bounds().size.height - gap - high
            } else {
                gap
            };
            let frame = CGRect::new(CGPoint::new(left, top), CGSize::new(wide, high));
            let piece = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), frame);
            piece.setStyle(NSGlassEffectViewStyle::Regular);
            piece.setCornerRadius(high / 2.0);
            piece.setContentView(Some(&label(mtm, words, wide, high)));
            content.addSubview_positioned_relativeTo(&piece, NSWindowOrderingMode::Above, None);
            held.pieces.push(piece);
        }
    });
}

fn label(mtm: MainThreadMarker, words: &str, wide: f64, high: f64) -> Retained<NSView> {
    let field = NSTextField::labelWithString(&NSString::from_str(words), mtm);
    field.setFont(Some(&NSFont::systemFontOfSize(14.0)));
    field.setTextColor(Some(&NSColor::labelColor()));
    field.sizeToFit();
    let size = field.frame().size;
    field.setFrameOrigin(CGPoint::new(
        (wide - size.width) / 2.0,
        (high - size.height) / 2.0,
    ));
    let around = NSView::initWithFrame(
        NSView::alloc(mtm),
        CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(wide, high)),
    );
    around.addSubview(&field);
    around
}
