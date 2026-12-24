//! Pictures of the screen, and what their pixels say.

use std::ffi::c_void;
use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;

use objc2_app_kit::{NSBitmapImageRep, NSColorRenderingIntent, NSColorSpace};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDataProvider, CGImage};
use objc2_foundation::NSData;
use serde::Serialize;

use super::Problem;

/// How much of the stage a picture shows around the window, in points.
pub const AROUND: f64 = 48.0;

/// Mean colors in sRGB, from 0 to 255.
#[derive(Clone, Serialize)]
pub struct Numbers {
    /// The middle of the window, 64 points away from every edge.
    pub middle: [f64; 3],
    /// How far its darkest and its brightest pixel are apart, in the green part.
    pub least: f64,
    pub most: f64,
    /// 32 places from the left edge to the right one, at half height.
    pub across: Vec<[u8; 3]>,
    /// Each point from 8 outside the left edge to 24 inside it, at half height.
    pub rim: Vec<[u8; 3]>,
}

/// Takes a part of the screen, in points from the upper left corner.
pub fn take(place: CGRect, file: &Path) -> Result<(), Problem> {
    let CGRect { origin, size } = place;
    let done = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-t", "png", "-R"])
        .arg(format!(
            "{},{},{},{}",
            origin.x, origin.y, size.width, size.height
        ))
        .arg(file)
        .status()?;
    if !done.success() || !file.exists() {
        return Err(format!("screencapture made no picture ({done})").into());
    }
    Ok(())
}

/// Reads a picture of the window with its surroundings.
pub fn measure(file: &Path) -> Result<Numbers, Problem> {
    let data = NSData::with_bytes(&std::fs::read(file)?);
    let picture = NSBitmapImageRep::imageRepWithData(&data)
        .and_then(|picture| {
            picture.bitmapImageRepByConvertingToColorSpace_renderingIntent(
                &NSColorSpace::sRGBColorSpace(),
                NSColorRenderingIntent::Default,
            )
        })
        .ok_or("the picture cannot be read")?;
    let (wide, high) = (picture.pixelsWide() as usize, picture.pixelsHigh() as usize);
    let (step, row) = (
        picture.bitsPerPixel() as usize / 8,
        picture.bytesPerRow() as usize,
    );
    let start = picture.bitmapData();
    if picture.bitsPerSample() != 8 || step < 3 || start.is_null() {
        return Err("the picture has an unexpected format".into());
    }
    // SAFETY: The picture owns this many bytes and lives until the end.
    let bytes = unsafe { std::slice::from_raw_parts(start, row * high) };
    let scale = wide as f64 / (super::WIDE + 2.0 * AROUND);
    // Of a box in points, counted from the upper left corner of the window.
    let mean = |left: f64, top: f64, width: f64, height: f64| {
        let pixel = |points: f64| ((points + AROUND) * scale).round() as usize;
        let (mut sum, mut least, mut most, mut count) = ([0.0; 3], 255.0_f64, 0.0_f64, 0.0);
        for y in pixel(top)..pixel(top + height).min(high) {
            for x in pixel(left)..pixel(left + width).min(wide) {
                let one = &bytes[y * row + x * step..][..3];
                for (part, value) in sum.iter_mut().zip(one) {
                    *part += f64::from(*value);
                }
                least = least.min(f64::from(one[1]));
                most = most.max(f64::from(one[1]));
                count += 1.0;
            }
        }
        (sum.map(|part| part / count), least, most)
    };
    let round = |color: [f64; 3]| color.map(|part| part.round() as u8);
    let (middle, least, most) = mean(64.0, 64.0, super::WIDE - 128.0, super::HIGH - 128.0);
    let half = super::HIGH / 2.0 - 10.0;
    let part = super::WIDE / 32.0;
    Ok(Numbers {
        middle: middle.map(|part| (part * 10.0).round() / 10.0),
        least,
        most,
        across: (0..32)
            .map(|at| round(mean(f64::from(at) * part, half, part, 20.0).0))
            .collect(),
        rim: (-8..24)
            .map(|at| round(mean(f64::from(at), half, 1.0, 20.0).0))
            .collect(),
    })
}

type Copy = unsafe extern "C-unwind" fn(CGRect, u32, u32, u32) -> *mut CGImage;

/// A function of macOS that copies a few pixels of the screen quickly. Newer
/// headers no longer have it, so it is looked up by name and may be missing.
pub struct Glimpse(Copy);

impl Glimpse {
    pub fn find() -> Option<Self> {
        // SAFETY: A plain look-up. The program links the framework already.
        let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"CGWindowListCreateImage".as_ptr()) };
        // SAFETY: The type is the one in the header CGWindow.h.
        (!found.is_null()).then(|| Self(unsafe { std::mem::transmute::<*mut c_void, Copy>(found) }))
    }

    /// The color of a small square around a place on the screen.
    pub fn at(&self, x: f64, y: f64) -> Option<[u8; 3]> {
        const ON_SCREEN_ONLY: u32 = 1;
        let place = CGRect::new(CGPoint::new(x - 4.0, y - 4.0), CGSize::new(8.0, 8.0));
        // SAFETY: All windows, no special window, the usual options. The caller
        // owns the picture that comes back.
        let image =
            unsafe { CFRetained::from_raw(NonNull::new((self.0)(place, ON_SCREEN_ONLY, 0, 0))?) };
        let data = CGDataProvider::data(CGImage::data_provider(Some(&image)).as_deref())?;
        let bytes = data.to_vec();
        Some([*bytes.get(2)?, *bytes.get(1)?, *bytes.first()?])
    }
}
