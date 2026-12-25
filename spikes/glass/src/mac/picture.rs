//! Pictures of the screen, and what their pixels say.

use std::ffi::c_void;
use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;

use objc2_app_kit::{NSBitmapImageRep, NSColorRenderingIntent, NSColorSpace};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDataProvider, CGImage};
use objc2_foundation::NSData;
use serde_json::{Value, json};

use super::Problem;

/// How much of the stage a picture shows around the window, in points.
pub const AROUND: f64 = 48.0;

/// Mean colors in sRGB, from 0 to 255.
pub struct Numbers {
    /// The middle of the window, 64 points away from every edge.
    pub middle: [u8; 3],
    /// The upper left corner, 2 points inside the edges.
    pub corner: [u8; 3],
    /// Each point from 4 outside the left edge to 8 inside it, at half height.
    pub rim: Vec<[u8; 3]>,
}

/// Takes the whole screen, or a part of it in points from the upper left corner.
pub fn take(place: Option<CGRect>, file: &Path) -> Result<(), Problem> {
    let mut command = Command::new("/usr/sbin/screencapture");
    command.args(["-x", "-t", "png"]);
    if let Some(CGRect { origin, size }) = place {
        command.arg("-R").arg(format!(
            "{},{},{},{}",
            origin.x, origin.y, size.width, size.height
        ));
    }
    let done = command.arg(file).status()?;
    if !done.success() || !file.exists() {
        return Err(format!("screencapture made no picture ({done})").into());
    }
    Ok(())
}

/// The pixels of a picture in sRGB.
struct Pixels {
    wide: usize,
    high: usize,
    colors: Vec<[u8; 3]>,
}

fn read(file: &Path) -> Result<Pixels, Problem> {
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
    let colors = (0..high)
        .flat_map(|y| bytes[y * row..][..wide * step].chunks_exact(step))
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    Ok(Pixels { wide, high, colors })
}

/// Reads a picture of the window with its surroundings.
pub fn measure(file: &Path) -> Result<Numbers, Problem> {
    let Pixels { wide, high, colors } = read(file)?;
    let scale = wide as f64 / (super::WIDE + 2.0 * AROUND);
    // Of a box in points, counted from the upper left corner of the window.
    let mean = |left: f64, top: f64, width: f64, height: f64| {
        let pixel = |points: f64| ((points + AROUND) * scale).round() as usize;
        let (mut sum, mut count) = ([0.0; 3], 0.0);
        for y in pixel(top)..pixel(top + height).min(high) {
            for x in pixel(left)..pixel(left + width).min(wide) {
                for (part, value) in sum.iter_mut().zip(colors[y * wide + x]) {
                    *part += f64::from(value);
                }
                count += 1.0;
            }
        }
        sum.map(|part: f64| (part / count).round() as u8)
    };
    let half = super::HIGH / 2.0 - 10.0;
    Ok(Numbers {
        middle: mean(64.0, 64.0, super::WIDE - 128.0, super::HIGH - 128.0),
        corner: mean(2.0, 2.0, 2.0, 2.0),
        rim: (-4..8)
            .map(|at| mean(f64::from(at), half, 1.0, 20.0))
            .collect(),
    })
}

/// The mean of 16 by 16 pixels in the middle of a picture.
pub fn middle(file: &Path) -> Result<[u8; 3], Problem> {
    let Pixels { wide, high, colors } = read(file)?;
    let mut sum = [0_u32; 3];
    for y in high / 2 - 8..high / 2 + 8 {
        for x in wide / 2 - 8..wide / 2 + 8 {
            for (part, value) in sum.iter_mut().zip(colors[y * wide + x]) {
                *part += u32::from(value);
            }
        }
    }
    Ok(sum.map(|part| (part / 256) as u8))
}

/// How many pixels of two pictures differ at all, and by how much at most.
pub fn compare(one: &Path, two: &Path) -> Result<Value, Problem> {
    let (one, two) = (read(one)?, read(two)?);
    if (one.wide, one.high) != (two.wide, two.high) {
        return Err("the pictures have different sizes".into());
    }
    let apart = one.colors.iter().zip(&two.colors).map(|(one, two)| {
        one.iter()
            .zip(two)
            .map(|(one, two)| one.abs_diff(*two))
            .max()
            .unwrap_or_default()
    });
    let (mut pixels, mut most) = (0, 0);
    for apart in apart.filter(|apart| *apart > 0) {
        pixels += 1;
        most = most.max(apart);
    }
    Ok(json!({ "pixels": pixels, "of": one.colors.len(), "most": most }))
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
