//! Small Windows helpers: strings, the PC's name, this program's path, opening things.
use std::path::PathBuf;

use windows::Win32::System::SystemInformation::{ComputerNameDnsHostname, GetComputerNameExW};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// The PC's name ("ALICE-PC"), as OwnWing lists the device.
pub fn device_name() -> String {
    let mut buf = [0u16; 256];
    let mut n = buf.len() as u32;
    let ok = unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(buf.as_mut_ptr())), &mut n) }.is_ok();
    let name = if ok { String::from_utf16_lossy(&buf[..n as usize]) } else { String::new() };
    if name.is_empty() { std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into()) } else { name }
}

pub fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// `ShellExecuteW "open"`: a URL, a drive, a folder.
pub fn open(target: &str) {
    unsafe { ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
}

/// Runs a program elevated (the UAC prompt), hidden.
pub fn run_elevated(program: &str, args: &str) {
    unsafe { ShellExecuteW(None, windows::core::w!("runas"), &HSTRING::from(program), &HSTRING::from(args), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_HIDE) };
}

/// `MAKEINTRESOURCE(1)`: the icon resource build.rs embeds (assets/OwnWing.ico).
#[allow(clippy::manual_dangling_ptr)]
pub fn icon_resource() -> PCWSTR {
    PCWSTR(1 as *const u16)
}
