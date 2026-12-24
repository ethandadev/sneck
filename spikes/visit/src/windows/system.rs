//! Facts about this PC, all read only, and how to open something.

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_SUCCESS, HANDLE};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::System::Console::{
    GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
};
use windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::System::Threading::CREATE_NEW_CONSOLE;
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

use crate::outcome::Version;

const VERSION: PCWSTR = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");

fn number(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut value = 0_u32;
    let mut size = 4_u32;
    // SAFETY: `value` has room for the four bytes that `size` promises.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    (result == ERROR_SUCCESS).then_some(value)
}

fn text(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut value = [0_u16; 64];
    let mut size = u32::try_from(size_of_val(&value)).ok()?;
    // SAFETY: `size` is the size of `value` in bytes.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let end = value.iter().position(|unit| *unit == 0)?;
    (result == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&value[..end]))
}

/// Such as 24H2.
pub fn version() -> Version {
    Version::new(&text(VERSION, w!("DisplayVersion")).unwrap_or_default())
}

/// Such as 26100.1234.
pub fn build() -> Version {
    let build = text(VERSION, w!("CurrentBuildNumber")).unwrap_or_default();
    let update = number(VERSION, w!("UBR")).unwrap_or_default();
    Version::new(&format!("{build}.{update}"))
}

/// Whether Windows blocks programs it does not know. The install script reads
/// the same value.
pub fn smart_app_control() -> &'static str {
    let key = w!(r"SYSTEM\CurrentControlSet\Control\CI\Policy");
    match number(key, w!("VerifiedAndReputablePolicyState")) {
        Some(0) => "off",
        Some(1) => "on",
        Some(2) => "evaluation",
        Some(_) => "unknown",
        None => "not there",
    }
}

/// Whether Windows knows this program as an installed package.
pub fn has_package_identity() -> bool {
    let mut length = 0;
    // SAFETY: with a length of zero nothing is written.
    let result = unsafe { GetCurrentPackageFullName(&mut length, None) };
    result != APPMODEL_ERROR_NO_PACKAGE
}

/// How long the PC has been awake since it started. Sleep does not count.
pub fn awake() -> Duration {
    let mut time = 0;
    // SAFETY: `time` is a valid place for the answer, which has steps of 100 ns.
    let read = unsafe { QueryUnbiasedInterruptTime(&mut time) };
    Duration::from_nanos(if read.as_bool() { time * 100 } else { 0 })
}

pub fn reduced_motion() -> bool {
    let mut animations = BOOL(1);
    // SAFETY: this setting writes one BOOL.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animations).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && !animations.as_bool()
}

/// Opens an address with the program the owner uses for it.
pub fn open(address: &str) -> bool {
    let address = HSTRING::from(address);
    // SAFETY: all texts end with a zero. A result above 32 means success.
    let result = unsafe { ShellExecuteW(None, w!("open"), &address, None, None, SW_SHOWNORMAL) };
    result.0 as usize > 32
}

/// Starts a console program in a new window of the terminal the owner uses.
pub fn start_in_terminal(command: &mut Command) -> std::io::Result<()> {
    // If this app writes into a terminal or a file, the program would inherit that
    // and use it instead of its own window.
    let ours = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|which| {
        // SAFETY: reading the table is always allowed.
        (which, unsafe { GetStdHandle(which) }.unwrap_or_default())
    });
    for (which, _) in ours {
        // SAFETY: the table may hold nothing, as it does in any app without a console.
        let _ = unsafe { SetStdHandle(which, HANDLE::default()) };
    }
    let started = command.creation_flags(CREATE_NEW_CONSOLE.0).spawn();
    for (which, handle) in ours {
        // SAFETY: the handle comes from the same table and is still open.
        let _ = unsafe { SetStdHandle(which, handle) };
    }
    started.map(drop)
}
