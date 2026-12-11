//! "OwnWing" in File Explorer's navigation pane, with the app's icon, opening the sync root.
//!
//! This is the registry registration OneDrive (for its personal and business folders) and Nextcloud's
//! Windows client make: a shell folder class under `HKCU\Software\Classes\CLSID\{…}` pinned to the
//! namespace tree (`System.IsPinnedToNameSpaceTree`), whose instance is the generic folder
//! (`{0E5AAE11-…}`) pointed at the folder by `TargetFolderPath`, plus its key under the desktop's
//! `NameSpace`. The entries are `logic::nav_pane_entries` (tested). It needs no package identity: the
//! WinRT way (`StorageProviderSyncRootManager.Register`) does, for an unpackaged exe like this one
//! (README.md § Explorer's navigation pane).
use std::path::Path;

use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};

use crate::logic::{self, HIDE_DESKTOP_ICONS, NAV_PANE_CLSID};
use crate::reg;

/// Puts the entry in the navigation pane (or brings it up to date: the exe may have moved).
pub fn add(exe: &Path, folder: &Path) -> Result<(), String> {
    for e in logic::nav_pane_entries(&exe.to_string_lossy(), &folder.to_string_lossy()) {
        reg::set(&e.key, e.name, &e.value)?;
    }
    refresh();
    Ok(())
}

/// Takes the entry out again (signing out).
pub fn remove() {
    for key in logic::nav_pane_keys() {
        reg::delete_tree(&key);
    }
    reg::delete_value(HIDE_DESKTOP_ICONS, NAV_PANE_CLSID);
    refresh();
}

/// Explorer reads the registry again.
fn refresh() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
