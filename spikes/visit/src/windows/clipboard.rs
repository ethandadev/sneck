//! The clipboard: keep what the owner copied, write test text, read it back.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::{ERROR_SUCCESS, GetLastError, GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{
    DeleteEnhMetaFile, GetEnhMetaFileBits, HENHMETAFILE, SetEnhMetaFileBits,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardFormatNameW, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::{PCWSTR, w};

use crate::keeper::{self, Refused, Replaced};

const TEXT: u32 = 13;
const BITMAP: u32 = 2;
const METAFILE: u32 = 3;
const PALETTE: u32 = 9;
const ENHANCED_METAFILE: u32 = 14;
/// Only the program that wrote these can draw or read them.
const DISPLAY_FORMATS: std::ops::RangeInclusive<u32> = 0x80..=0x8e;
const PRIVATE_FORMATS: std::ops::RangeInclusive<u32> = 0x200..=0x3ff;
/// Tells our own entries from everything else.
const OURS: PCWSTR = w!("sneck.launcher.visit");
/// More than this is not kept, and the test does not start.
const MOST_BYTES: usize = 256 * 1024 * 1024;

/// Counts up whenever anybody changes the clipboard.
pub fn changes() -> i64 {
    // SAFETY: it takes nothing.
    unsafe { GetClipboardSequenceNumber() }.into()
}

fn format(name: PCWSTR) -> u32 {
    // SAFETY: the name ends with a zero. The same name always gives the same number.
    unsafe { RegisterClipboardFormatW(name) }
}

/// The clipboard, opened. Only one program can have it open at a time.
struct Open(HWND);

impl Open {
    fn new() -> Option<Self> {
        // Windows refuses new content from a program without a window.
        // SAFETY: "Static" is a class of the system, and a message window is
        // never visible.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .ok()?;
        for _ in 0..50 {
            // SAFETY: the window is ours.
            if unsafe { OpenClipboard(Some(window)) }.is_ok() {
                return Some(Self(window));
            }
            // Another program is reading it.
            sleep(Duration::from_millis(10));
        }
        // SAFETY: the window is ours.
        let _ = unsafe { DestroyWindow(window) };
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: we opened the clipboard, and the window is ours.
        unsafe {
            let _ = CloseClipboard();
            let _ = DestroyWindow(self.0);
        }
    }
}

/// Puts one format on the open clipboard.
fn put(format: u32, bytes: &[u8]) -> bool {
    // SAFETY: the memory has room for the bytes. Windows owns it once
    // SetClipboardData succeeded, and otherwise we free it.
    unsafe {
        // Windows takes a size of zero for discarded memory.
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) else {
            return false;
        };
        let place = GlobalLock(memory).cast::<u8>();
        if place.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        place.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        // It reports an error although it worked, if nobody else has a lock.
        let _ = GlobalUnlock(memory);
        let put = SetClipboardData(format, Some(HANDLE(memory.0))).is_ok();
        if !put {
            let _ = GlobalFree(Some(memory));
        }
        put
    }
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Replaces everything on the clipboard if it is still in this state. `put` adds the
/// new content.
fn replace(state: i64, put: impl FnOnce() -> bool) -> Replaced {
    let Some(open) = Open::new() else {
        return Replaced::Failed(state);
    };
    // Nobody else can change it from here on.
    if changes() != state {
        return Replaced::Newer;
    }
    // SAFETY: the clipboard is open.
    let done = unsafe { EmptyClipboard() }.is_ok() && put();
    drop(open);
    if done {
        Replaced::Yes(changes())
    } else {
        Replaced::Failed(changes())
    }
}

/// Writes test text that stays out of clipboard histories and off other devices.
pub fn write_test(text: &str, state: i64) -> Replaced {
    let no = 0_u32.to_le_bytes();
    let marks: [(PCWSTR, &[u8]); 4] = [
        (w!("ExcludeClipboardContentFromMonitorProcessing"), &[1]),
        (w!("CanIncludeInClipboardHistory"), &no),
        (w!("CanUploadToCloudClipboard"), &no),
        (OURS, &[1]),
    ];
    let replaced = replace(state, || {
        marks.iter().all(|(name, bytes)| put(format(*name), bytes)) && put(TEXT, &wide(text))
    });
    match replaced {
        // Somebody else was faster than the look at the new state.
        Replaced::Yes(_) if !is_ours() => Replaced::Newer,
        replaced => replaced,
    }
}

/// Writes text the owner asked for, such as the result.
pub fn write(text: &str) -> bool {
    let replaced = replace(changes(), || put(TEXT, &wide(text)));
    matches!(replaced, Replaced::Yes(_))
}

fn is_ours() -> bool {
    // SAFETY: any format number is allowed.
    unsafe { IsClipboardFormatAvailable(format(OURS)) }.is_ok()
}

/// Reads one format that is kept in plain memory.
fn bytes(format: u32) -> Option<Vec<u8>> {
    // SAFETY: the clipboard is open. The memory is valid until it is closed, and
    // GlobalSize says how large it is.
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let place = GlobalLock(memory).cast::<u8>();
        if place.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(place, GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

pub fn read() -> Option<String> {
    let _open = Open::new()?;
    let units: Vec<u16> = bytes(TEXT)?
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// The two OLE formats point into the program that wrote them. OLE makes new
/// ones when it needs them.
fn belongs_to_ole(format: u32) -> bool {
    let mut name = [0_u16; 64];
    // SAFETY: `name` has the size that the function sees.
    let length = unsafe { GetClipboardFormatNameW(format, &mut name) };
    let name = String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or_default()]);
    ["DataObject", "Ole Private Data"].contains(&name.as_str())
}

/// The clipboard for the tests.
pub struct Board;

impl crate::borrowed::Board for Board {
    fn changes(&mut self) -> i64 {
        changes()
    }

    fn write_test(&mut self, text: &str, state: i64) -> Replaced {
        write_test(text, state)
    }

    fn read(&mut self) -> Option<String> {
        read()
    }
}

enum Data {
    Bytes(Vec<u8>),
    Metafile(Vec<u8>),
}

/// What the owner had copied, in every form that can be put back.
#[derive(Default)]
pub struct Kept(Vec<(u32, Data)>);

fn metafile() -> Option<Vec<u8>> {
    // SAFETY: the clipboard is open. The first call asks for the size.
    unsafe {
        let picture = HENHMETAFILE(GetClipboardData(ENHANCED_METAFILE).ok()?.0);
        let mut bytes = vec![0; GetEnhMetaFileBits(picture, None) as usize];
        let read = GetEnhMetaFileBits(picture, Some(&mut bytes)) as usize;
        (read == bytes.len() && read > 0).then_some(bytes)
    }
}

impl keeper::Clipboard for Kept {
    fn remember(&mut self) -> Result<keeper::Kept, Refused> {
        let _open = Open::new().ok_or(Refused::Busy)?;
        let (mut total, mut left_out) = (0, 0);
        let mut format = 0;
        loop {
            // SAFETY: the clipboard is open.
            format = unsafe { EnumClipboardFormats(format) };
            let data = match format {
                // SAFETY: it takes nothing.
                0 if unsafe { GetLastError() } != ERROR_SUCCESS => return Err(Refused::Busy),
                0 => break,
                // Windows makes these again from the picture formats that are kept.
                BITMAP | METAFILE | PALETTE => continue,
                _ if belongs_to_ole(format) => continue,
                _ if PRIVATE_FORMATS.contains(&format) || DISPLAY_FORMATS.contains(&format) => None,
                ENHANCED_METAFILE => metafile().map(Data::Metafile),
                _ => bytes(format).map(Data::Bytes),
            };
            let Some(data) = data else {
                left_out += 1;
                continue;
            };
            total += match &data {
                Data::Bytes(bytes) | Data::Metafile(bytes) => bytes.len(),
            };
            if total > MOST_BYTES {
                return Err(Refused::TooLarge);
            }
            self.0.push((format, data));
        }
        if self.0.is_empty() && left_out > 0 {
            return Err(Refused::Unreadable);
        }
        Ok(keeper::Kept {
            // Nobody else can change it while we have it open.
            changes: changes(),
            forms: u32::try_from(self.0.len()).unwrap_or(u32::MAX),
            left_out,
        })
    }

    fn changes(&mut self) -> i64 {
        changes()
    }

    fn release_keys(&mut self) {
        super::keys::release();
    }

    fn is_ours(&mut self) -> bool {
        is_ours()
    }

    fn put_back(&mut self, state: i64) -> Replaced {
        replace(state, || {
            let mut all = true;
            for (format, data) in &self.0 {
                all &= match data {
                    Data::Bytes(bytes) => put(*format, bytes),
                    Data::Metafile(bytes) => put_metafile(bytes),
                };
            }
            all
        })
    }
}

fn put_metafile(bytes: &[u8]) -> bool {
    // SAFETY: the bytes came from a picture of this kind. Windows owns the new one
    // once SetClipboardData succeeded, and otherwise we delete it.
    unsafe {
        let picture = SetEnhMetaFileBits(bytes);
        if picture.is_invalid() {
            return false;
        }
        let put = SetClipboardData(ENHANCED_METAFILE, Some(HANDLE(picture.0))).is_ok();
        if !put {
            let _ = DeleteEnhMetaFile(Some(picture));
        }
        put
    }
}
