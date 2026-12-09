//! The drive: Files' WebDAV mapped as a network drive letter (`WNetAddConnection2W`), and its look in
//! File Explorer (the name "OwnWing" and the OwnWing icon, from HKCU).
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::NetworkManagement::WNet::{NETRESOURCEW, NET_CONNECT_FLAGS, RESOURCETYPE_DISK, WNetAddConnection2W, WNetCancelConnection2W, WNetGetConnectionW};
use windows::Win32::Storage::FileSystem::GetLogicalDrives;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::logic::{self, DRIVE_LABEL};
use crate::reg;
use crate::texts::wnet_problem;
use crate::words::t;

/// The drive letters in use (`GetLogicalDrives`, bit 0 = A).
pub fn used_mask() -> u32 {
    unsafe { GetLogicalDrives() }
}

/// What a network drive letter is mapped to, when it is one.
fn remote_of(letter: char) -> Option<String> {
    let local = HSTRING::from(logic::local_name(letter));
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    let r = unsafe { WNetGetConnectionW(&local, Some(PWSTR(buf.as_mut_ptr())), &mut n) };
    (r == WIN32_ERROR(0)).then(|| String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())]))
}

/// Whether `letter` is mapped to this Files (WebClient reports it as `\\host@SSL\DavWWWRoot\OwnWing`).
pub fn is_ours(letter: char, files_url: &str) -> bool {
    let Some(want) = logic::remote_name(files_url) else { return false };
    let host = want.trim_start_matches('\\').split('\\').next().unwrap_or("").to_ascii_lowercase();
    remote_of(letter).is_some_and(|r| r.to_ascii_lowercase().contains(&host))
}

fn cancel(letter: char) {
    let _ = unsafe { WNetCancelConnection2W(&HSTRING::from(logic::local_name(letter)), NET_CONNECT_FLAGS(0), true) };
}

/// Maps the drive. The app password goes to Windows for this connection only (not saved there:
/// flags 0, the app connects again when it starts). An error is a sentence for the person.
pub fn connect(letter: char, files_url: &str, username: &str, password: &str) -> Result<(), String> {
    let remote = logic::remote_name(files_url).ok_or_else(|| t("drive.problem.https", "Files' address has to start with https://"))?;
    let bit = 1u32 << (letter.to_ascii_uppercase() as u8 - b'A');
    if used_mask() & bit != 0 {
        if !is_ours(letter, files_url) {
            return Err(wnet_problem(85));
        }
        // a connection of ours from before (a crash, a restart): start again with fresh credentials
        cancel(letter);
    }
    let mut local: Vec<u16> = logic::local_name(letter).encode_utf16().chain([0]).collect();
    let mut remote_w: Vec<u16> = remote.encode_utf16().chain([0]).collect();
    let nr = NETRESOURCEW { dwType: RESOURCETYPE_DISK, lpLocalName: PWSTR(local.as_mut_ptr()), lpRemoteName: PWSTR(remote_w.as_mut_ptr()), ..Default::default() };
    let user = HSTRING::from(username);
    let pass = HSTRING::from(password);
    let r = unsafe { WNetAddConnection2W(&nr, PCWSTR(pass.as_ptr()), PCWSTR(user.as_ptr()), Default::default()) };
    if r != WIN32_ERROR(0) {
        return Err(wnet_problem(r.0));
    }
    style(letter, files_url);
    Ok(())
}

/// Unmaps the drive (forced: open files are closed) and takes its look away.
pub fn disconnect(letter: char, files_url: &str) {
    if remote_of(letter).is_some() {
        cancel(letter);
    }
    unstyle(letter, files_url);
}

/// "OwnWing" and the OwnWing icon instead of "OwnWing (\\files.example.com@SSL)": the label Explorer
/// keeps for the mount point, and the per-drive icon and label.
pub fn style(letter: char, files_url: &str) {
    if let Some(key) = logic::mount_point_key(files_url) {
        let _ = reg::set_string(&format!(r"{}\{key}", logic::MOUNT_POINTS), Some("_LabelFromReg"), DRIVE_LABEL);
    }
    let drive = logic::drive_style_key(letter);
    let icon = format!("\"{}\",0", crate::winutil::exe_path().display());
    let _ = reg::set_string(&format!(r"{drive}\DefaultIcon"), None, &icon);
    let _ = reg::set_string(&format!(r"{drive}\DefaultLabel"), None, DRIVE_LABEL);
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Removes what `style` wrote.
pub fn unstyle(letter: char, files_url: &str) {
    if let Some(key) = logic::mount_point_key(files_url) {
        reg::delete_value(&format!(r"{}\{key}", logic::MOUNT_POINTS), "_LabelFromReg");
    }
    reg::delete_tree(&logic::drive_style_key(letter));
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
