//! Whether Windows reads text in a picture for a program without a package
//! identity. The picture is drawn here and never shows the screen.

use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, ETO_OPTIONS, ExtTextOutW,
    FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, GdiFlush, HGDIOBJ, PatBlt,
    SelectObject, SetBkColor, SetTextColor, WHITENESS,
};
use windows::core::{Result, w};

const WIDTH: i32 = 640;
const HEIGHT: i32 = 120;
/// Capital letters and digits that every Latin recognizer knows.
const TEXT: &str = "HELLO 2468";

pub struct Recognition {
    pub languages: u32,
    pub read_correctly: bool,
    /// What Windows answered if it did not read at all.
    pub error: Option<i32>,
}

pub fn check() -> Recognition {
    let languages = OcrEngine::AvailableRecognizerLanguages()
        .and_then(|languages| languages.Size())
        .unwrap_or_default();
    let (read_correctly, error) = match read() {
        Ok(text) => (text.split_whitespace().eq(TEXT.split_whitespace()), None),
        Err(error) => (false, Some(error.code().0)),
    };
    Recognition {
        languages,
        read_correctly,
        error,
    }
}

fn read() -> Result<String> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(&draw()?)?;
    let picture = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        WIDTH,
        HEIGHT,
        BitmapAlphaMode::Ignore,
    )?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let text = engine.RecognizeAsync(&picture)?.join()?.Text()?;
    Ok(text.to_string_lossy())
}

/// Black text on white, as four bytes for each pixel.
fn draw() -> Result<Vec<u8>> {
    let layout = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: WIDTH,
            // Negative, so that the first row is the top one.
            biHeight: -HEIGHT,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let mut pixels = std::ptr::null_mut();
    // SAFETY: everything created here is deleted here, after it is no longer in
    // use. `pixels` points to WIDTH x HEIGHT pixels until the bitmap is deleted.
    unsafe {
        let canvas = CreateCompatibleDC(None);
        let bitmap = CreateDIBSection(Some(canvas), &layout, DIB_RGB_COLORS, &mut pixels, None, 0)?;
        let font = CreateFontW(
            64,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(0),
            0,
            w!("Segoe UI"),
        );
        let old_bitmap = SelectObject(canvas, HGDIOBJ(bitmap.0));
        let old_font = SelectObject(canvas, HGDIOBJ(font.0));
        let _ = PatBlt(canvas, 0, 0, WIDTH, HEIGHT, WHITENESS);
        SetTextColor(canvas, COLORREF(0));
        SetBkColor(canvas, COLORREF(0x00ff_ffff));
        let _ = ExtTextOutW(
            canvas,
            40,
            24,
            ETO_OPTIONS(0),
            None::<*const RECT>,
            windows::core::PCWSTR(text.as_ptr()),
            text.len() as u32,
            None,
        );
        let _ = GdiFlush();
        let size = (WIDTH * HEIGHT * 4) as usize;
        let bytes = std::slice::from_raw_parts(pixels.cast::<u8>(), size).to_vec();
        SelectObject(canvas, old_bitmap);
        SelectObject(canvas, old_font);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteDC(canvas);
        Ok(bytes)
    }
}
