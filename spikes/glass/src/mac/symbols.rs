//! Symbols of the system, asked for by name while the program runs, and drawn as
//! pictures that a page uses as a mask. Nothing of them is kept in the repository.

use std::time::Instant;

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSColor, NSDeviceRGBColorSpace, NSFontWeight,
    NSFontWeightBlack, NSFontWeightBold, NSFontWeightHeavy, NSFontWeightLight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSFontWeightThin, NSFontWeightUltraLight,
    NSGraphicsContext, NSImage, NSImageSymbolConfiguration, NSImageSymbolScale, NSImageView,
    NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDataBase64EncodingOptions, NSDictionary, NSString};
use serde_json::{Value, json};

use super::Problem;

/// What a page asks for.
pub struct Wish {
    pub name: String,
    /// The size of the text that the symbol goes with, in points.
    pub size: f64,
    pub weight: f64,
    pub scale: String,
    /// "monochrome", "hierarchical" or "multicolor".
    pub rendering: String,
    /// Pixels for each point of the screen.
    pub pixels: f64,
}

impl Wish {
    pub fn new(name: &str, size: f64, weight: f64, scale: &str, pixels: f64) -> Self {
        Self {
            name: name.to_owned(),
            size,
            weight,
            scale: scale.to_owned(),
            rendering: "monochrome".to_owned(),
            pixels,
        }
    }

    pub fn read(asked: &Value) -> Self {
        let word = |key: &str, usual: &str| asked[key].as_str().unwrap_or(usual).to_owned();
        Self {
            name: word("name", ""),
            size: asked["size"].as_f64().unwrap_or(13.0),
            weight: asked["weight"].as_f64().unwrap_or(400.0),
            scale: word("scale", "medium"),
            rendering: word("rendering", "monochrome"),
            pixels: asked["pixels"].as_f64().unwrap_or(2.0),
        }
    }
}

/// The weight of AppKit for a weight of CSS.
pub fn weight(css: f64) -> NSFontWeight {
    // SAFETY: Constants of AppKit that never change.
    unsafe {
        match css as u32 {
            0..=149 => NSFontWeightUltraLight,
            150..=249 => NSFontWeightThin,
            250..=349 => NSFontWeightLight,
            350..=449 => NSFontWeightRegular,
            450..=549 => NSFontWeightMedium,
            550..=649 => NSFontWeightSemibold,
            650..=749 => NSFontWeightBold,
            750..=849 => NSFontWeightHeavy,
            _ => NSFontWeightBlack,
        }
    }
}

/// The symbol with this name in the size that was asked for, if there is one.
pub fn find(wish: &Wish) -> Option<Retained<NSImage>> {
    let name = NSString::from_str(&wish.name);
    let plain = NSImage::imageWithSystemSymbolName_accessibilityDescription(&name, None)?;
    let scale = match wish.scale.as_str() {
        "small" => NSImageSymbolScale::Small,
        "large" => NSImageSymbolScale::Large,
        _ => NSImageSymbolScale::Medium,
    };
    let mut wanted = NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
        wish.size,
        weight(wish.weight),
        scale,
    );
    let colors = match wish.rendering.as_str() {
        // Its layers become more and less clear, and the page gives the color.
        "hierarchical" => Some(
            NSImageSymbolConfiguration::configurationWithHierarchicalColor(&NSColor::blackColor()),
        ),
        "multicolor" => Some(NSImageSymbolConfiguration::configurationPreferringMulticolor()),
        _ => None,
    };
    if let Some(colors) = colors {
        wanted = wanted.configurationByApplyingConfiguration(&colors);
    }
    plain.imageWithSymbolConfiguration(&wanted)
}

pub struct Drawn {
    /// The size of the picture in points. It always fills whole pixels.
    pub size: CGSize,
    /// What counts when the symbol is put next to something, from the upper left
    /// corner of the picture. Small parts, such as a badge, may stick out of it.
    pub place: CGRect,
    pub picture: Retained<NSBitmapImageRep>,
}

/// Draws it black on nothing.
pub fn draw(symbol: &NSImage, pixels: f64) -> Result<Drawn, Problem> {
    let exact = symbol.size();
    let whole = |points: f64| (points * pixels - 0.01).ceil().max(1.0);
    let (wide, high) = (whole(exact.width), whole(exact.height));
    let size = CGSize::new(wide / pixels, high / pixels);
    // SAFETY: The system gets the memory for the pixels itself. The numbers fit
    // together: 4 parts of 8 bits.
    let picture = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            wide as isize,
            high as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }
    .ok_or("there is no memory for a picture")?;
    picture.setSize(size);
    let paper = NSGraphicsContext::graphicsContextWithBitmapImageRep(&picture)
        .ok_or("nothing can be drawn into the picture")?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&paper));
    // At the lower left corner, where AppKit counts from.
    symbol.drawInRect(CGRect::new(CGPoint::new(0.0, 0.0), exact));
    paper.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    let inner = symbol.alignmentRect();
    Ok(Drawn {
        size,
        place: CGRect::new(
            CGPoint::new(
                inner.origin.x,
                size.height - inner.origin.y - inner.size.height,
            ),
            inner.size,
        ),
        picture,
    })
}

fn png(picture: &NSBitmapImageRep) -> Option<String> {
    // SAFETY: No properties, so there is none of a wrong type.
    let data = unsafe {
        picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    let words = data.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty());
    Some(format!("data:image/png;base64,{words}"))
}

/// The answer to a page: the picture and where it goes, or that there is none.
pub fn answer(asked: &Value) -> Value {
    let wish = Wish::read(asked);
    let missing = json!({ "name": wish.name, "state": "missing" });
    let Some(symbol) = find(&wish) else {
        return missing;
    };
    let Ok(drawn) = draw(&symbol, wish.pixels) else {
        return missing;
    };
    // Whole pixels, or the page would have to blur it.
    let snap = |points: f64| (points * wish.pixels).round() / wish.pixels;
    let CGRect { origin, size } = drawn.place;
    json!({
        "name": wish.name,
        "state": "there",
        "picture": png(&drawn.picture),
        "size": [drawn.size.width, drawn.size.height],
        "place": [snap(origin.x), snap(origin.y), snap(size.width), snap(size.height)],
        "exact": [origin.x, origin.y, size.width, size.height],
    })
}

/// The box around all pixels that have any color, in points from the upper left
/// corner of the picture.
fn ink(drawn: &Drawn, pixels: f64) -> Option<[f64; 4]> {
    let picture = &drawn.picture;
    let (wide, high) = (picture.pixelsWide() as usize, picture.pixelsHigh() as usize);
    let row = picture.bytesPerRow() as usize;
    let start = picture.bitmapData();
    if start.is_null() {
        return None;
    }
    // SAFETY: The picture owns this many bytes and lives until the end.
    let bytes = unsafe { std::slice::from_raw_parts(start, row * high) };
    let mut around: Option<[usize; 4]> = None;
    for y in 0..high {
        for x in 0..wide {
            if bytes[y * row + x * 4 + 3] > 40 {
                let now = around.unwrap_or([x, y, x, y]);
                around = Some([now[0].min(x), now[1].min(y), now[2].max(x), now[3].max(y)]);
            }
        }
    }
    let [left, top, right, bottom] = around?;
    Some([
        left as f64 / pixels,
        top as f64 / pixels,
        (right + 1 - left) as f64 / pixels,
        (bottom + 1 - top) as f64 / pixels,
    ])
}

/// How large a symbol is and how it sits on a line of text.
pub fn numbers(mtm: MainThreadMarker, wish: &Wish) -> Value {
    let Some(symbol) = find(wish) else {
        return json!({ "name": wish.name, "state": "missing" });
    };
    let size = symbol.size();
    let view = NSImageView::imageViewWithImage(&symbol, mtm);
    view.setFrameSize(view.fittingSize());
    let own: &NSView = &view;
    let drawn = draw(&symbol, wish.pixels).ok();
    json!({
        "name": wish.name,
        "size": wish.size,
        "weight": wish.weight,
        "scale": wish.scale,
        "picture": [size.width, size.height],
        "place": drawn.as_ref().map(|drawn| {
            let CGRect { origin, size } = drawn.place;
            [origin.x, origin.y, size.width, size.height]
        }),
        "ink": drawn.as_ref().and_then(|drawn| ink(drawn, wish.pixels)),
        "view": [own.frame().size.width, own.frame().size.height],
        "view baseline from bottom": own.lastBaselineOffsetFromBottom(),
        "view baseline from top": own.firstBaselineOffsetFromTop(),
    })
}

/// How long it takes to draw these symbols, one after the other.
pub fn time(names: &[String], size: f64) -> Value {
    let ms = |start: Instant| (start.elapsed().as_secs_f64() * 100_000.0).round() / 100.0;
    let wishes: Vec<_> = names
        .iter()
        .map(|name| Wish::new(name, size, 400.0, "medium", 2.0))
        .collect();
    let mut rounds = Vec::new();
    for _ in 0..3 {
        let start = Instant::now();
        let found: Vec<_> = wishes.iter().filter_map(find).collect();
        let found_ms = ms(start);
        let start = Instant::now();
        let drawn: Vec<_> = found.iter().filter_map(|one| draw(one, 2.0).ok()).collect();
        let drawn_ms = ms(start);
        let start = Instant::now();
        let bytes: usize = drawn
            .iter()
            .filter_map(|one| png(&one.picture))
            .map(|words| words.len())
            .sum();
        rounds.push(json!({
            "found": found.len(), "finding ms": found_ms, "drawing ms": drawn_ms,
            "packing ms": ms(start), "bytes for the page": bytes,
        }));
    }
    json!({ "symbols": names.len(), "size": size, "rounds": rounds })
}
