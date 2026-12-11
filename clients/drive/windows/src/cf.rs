//! The sync root on the Cloud Files API (cfapi): `%USERPROFILE%\OwnWing` registered with Windows;
//! every file a placeholder (its name, size and time, no content) until it is opened, when Windows
//! asks us for the bytes (`fetch_data` → the engine's ranged download). A file or folder marked
//! "Always keep on this device" (pinned) is downloaded by the next pass; "Free up space" makes it a
//! placeholder again (Windows does that itself). Each placeholder's identity is its Files id.
//! The entry in Explorer's navigation pane is `navpane.rs`'s.
use std::fs;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, UNIX_EPOCH};

use crate::sync::engine::{Engine, Fill, LocalSide, ReadSeekSend};
use crate::sync::files::Node;
use crate::sync::mirror::skipped;
use crate::sync::planner::LocalEntry;
use crate::{Error, Result};
use windows::Win32::Foundation::{HANDLE, NTSTATUS};
use windows::Win32::Storage::CloudFilters::*;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS};
use windows::core::{GUID, HSTRING, PCWSTR};

const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
const PINNED: u32 = 0x0008_0000;
const REPARSE_POINT: u32 = 0x0000_0400;
const STATUS_SUCCESS: NTSTATUS = NTSTATUS(0);
const STATUS_UNSUCCESSFUL: NTSTATUS = NTSTATUS(0xC000_0001u32 as i32);
/// OwnWing's provider id with Windows (fixed: it names this sync engine).
const PROVIDER: GUID = GUID::from_u128(0x6f776e77_696e_4700_8000_00006465736b);
/// Bytes per transfer while hydrating (a multiple of 4 KiB, as cfapi wants).
const CHUNK: i64 = 4 << 20;

/// The engine the callbacks download through (set once signed in).
pub static ENGINE: RwLock<Option<Arc<Engine>>> = RwLock::new(None);

fn io(e: windows::core::Error) -> Error {
    Error::Io(std::io::Error::other(e.to_string()))
}

fn filetime(ms: i64) -> i64 {
    ms * 10_000 + 116_444_736_000_000_000
}

fn metadata(node: &Node) -> CF_FS_METADATA {
    let t = filetime(node.mtime);
    let attrs = if node.folder { FILE_ATTRIBUTE_DIRECTORY.0 } else { FILE_ATTRIBUTE_NORMAL.0 };
    CF_FS_METADATA { BasicInfo: FILE_BASIC_INFO { CreationTime: t, LastAccessTime: t, LastWriteTime: t, ChangeTime: t, FileAttributes: attrs }, FileSize: if node.folder { 0 } else { node.size } }
}

fn identity(node: &Node) -> Vec<u8> {
    node.id.to_string().into_bytes()
}

fn mtime_ms(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Registers (or updates) the sync root with Windows.
pub fn register(root: &Path, name: &str) -> Result<()> {
    fs::create_dir_all(root)?;
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let version: Vec<u16> = env!("CARGO_PKG_VERSION").encode_utf16().chain([0]).collect();
    let reg = CF_SYNC_REGISTRATION {
        StructSize: std::mem::size_of::<CF_SYNC_REGISTRATION>() as u32,
        ProviderName: PCWSTR(name.as_ptr()),
        ProviderVersion: PCWSTR(version.as_ptr()),
        ProviderId: PROVIDER,
        ..Default::default()
    };
    let policies = CF_SYNC_POLICIES {
        StructSize: std::mem::size_of::<CF_SYNC_POLICIES>() as u32,
        // a file opens as soon as its first bytes are there (a video starts playing); Storage Sense may free it
        Hydration: CF_HYDRATION_POLICY { Primary: CF_HYDRATION_POLICY_PROGRESSIVE, Modifier: CF_HYDRATION_POLICY_MODIFIER_AUTO_DEHYDRATION_ALLOWED },
        // the engine makes every placeholder itself: Windows never asks for a folder's contents
        Population: CF_POPULATION_POLICY { Primary: CF_POPULATION_POLICY_ALWAYS_FULL, Modifier: CF_POPULATION_POLICY_MODIFIER(0) },
        InSync: CF_INSYNC_POLICY_TRACK_ALL,
        HardLink: CF_HARDLINK_POLICY_NONE,
        PlaceholderManagement: CF_PLACEHOLDER_MANAGEMENT_POLICY_DEFAULT,
    };
    unsafe { CfRegisterSyncRoot(&HSTRING::from(root.as_os_str()), &reg, &policies, CF_REGISTER_FLAG_UPDATE) }.map_err(io)
}

/// Takes the sync root off Windows' list (signing out); the folder's files stay where they are.
pub fn unregister(root: &Path) {
    let _ = unsafe { CfUnregisterSyncRoot(&HSTRING::from(root.as_os_str())) };
}

/// Removes everything in the sync root (placeholders and the files kept on this device). Call it
/// while the root is still registered.
pub fn wipe(root: &Path) -> Result<()> {
    for e in fs::read_dir(root)? {
        let e = e?;
        if e.file_type()?.is_dir() { fs::remove_dir_all(e.path())? } else { fs::remove_file(e.path())? }
    }
    Ok(())
}

static CALLBACKS: [CF_CALLBACK_REGISTRATION; 2] = [
    CF_CALLBACK_REGISTRATION { Type: CF_CALLBACK_TYPE_FETCH_DATA, Callback: Some(fetch_data) },
    CF_CALLBACK_REGISTRATION { Type: CF_CALLBACK_TYPE_NONE, Callback: None },
];

/// Connects the callbacks (hydration); keep the key for `disconnect`.
pub fn connect(root: &Path) -> Result<CF_CONNECTION_KEY> {
    unsafe { CfConnectSyncRoot(&HSTRING::from(root.as_os_str()), CALLBACKS.as_ptr(), None, CF_CONNECT_FLAG_REQUIRE_FULL_FILE_PATH) }.map_err(io)
}

pub fn disconnect(key: CF_CONNECTION_KEY) {
    let _ = unsafe { CfDisconnectSyncRoot(key) };
}

/// Windows needs a file's bytes (it was opened): download the range asked, in chunks, on a thread
/// of our own (the callback returns at once).
unsafe extern "system" fn fetch_data(info: *const CF_CALLBACK_INFO, params: *const CF_CALLBACK_PARAMETERS) {
    let (info, p) = unsafe { (&*info, (*params).Anonymous.FetchData) };
    let id = unsafe { std::slice::from_raw_parts(info.FileIdentity as *const u8, info.FileIdentityLength as usize) };
    let id: Option<i64> = std::str::from_utf8(id).ok().and_then(|s| s.parse().ok());
    let (key, transfer, request) = (info.ConnectionKey, info.TransferKey, info.RequestKey);
    let (offset, len) = (p.RequiredFileOffset, p.RequiredLength);
    std::thread::spawn(move || hydrate(key, transfer, request, id, offset, len));
}

fn send(key: CF_CONNECTION_KEY, transfer: i64, request: i64, status: NTSTATUS, buf: &[u8], offset: i64, len: i64) -> windows::core::Result<()> {
    let op = CF_OPERATION_INFO { StructSize: std::mem::size_of::<CF_OPERATION_INFO>() as u32, Type: CF_OPERATION_TYPE_TRANSFER_DATA, ConnectionKey: key, TransferKey: transfer, RequestKey: request, ..Default::default() };
    let mut params = CF_OPERATION_PARAMETERS {
        ParamSize: std::mem::size_of::<CF_OPERATION_PARAMETERS>() as u32,
        Anonymous: CF_OPERATION_PARAMETERS_0 {
            TransferData: CF_OPERATION_PARAMETERS_0_0 { Flags: CF_OPERATION_TRANSFER_DATA_FLAG_NONE, CompletionStatus: status, Buffer: if buf.is_empty() { std::ptr::null() } else { buf.as_ptr() as _ }, Offset: offset, Length: len },
        },
    };
    unsafe { CfExecute(&op, &mut params) }
}

fn hydrate(key: CF_CONNECTION_KEY, transfer: i64, request: i64, id: Option<i64>, offset: i64, len: i64) {
    let engine = ENGINE.read().unwrap().clone();
    let (Some(engine), Some(id)) = (engine, id) else {
        let _ = send(key, transfer, request, STATUS_UNSUCCESSFUL, &[], offset, len);
        return;
    };
    let end = offset + len;
    let mut at = offset;
    while at < end {
        let n = CHUNK.min(end - at);
        let mut buf = Vec::with_capacity(n as usize);
        match engine.download(id, at as u64, Some(n as u64), &mut buf) {
            Ok(got) if got > 0 => {
                if send(key, transfer, request, STATUS_SUCCESS, &buf, at, got as i64).is_err() {
                    return; // cancelled (the file was closed)
                }
                at += got as i64;
            }
            _ => {
                let _ = send(key, transfer, request, STATUS_UNSUCCESSFUL, &[], at, end - at);
                return;
            }
        }
    }
}

/// The sync root as the engine's local side.
pub struct CfSide {
    pub root: PathBuf,
}

impl CfSide {
    fn at(&self, path: &str) -> PathBuf {
        path.split('/').fold(self.root.clone(), |p, part| p.join(part))
    }

    fn stat(&self, path: &str) -> Result<(i64, i64)> {
        let m = fs::metadata(self.at(path))?;
        Ok((mtime_ms(&m), m.len() as i64))
    }

    fn handle(&self, path: &str) -> Result<fs::File> {
        Ok(fs::OpenOptions::new().read(true).write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(self.at(path))?)
    }

    fn placeholder(&self, path: &str, node: &Node) -> Result<()> {
        let full = self.at(path);
        let dir = full.parent().unwrap_or(&self.root).to_path_buf();
        let name: Vec<u16> = full.file_name().map(|n| n.to_string_lossy().encode_utf16().chain([0]).collect()).unwrap_or_default();
        let id = identity(node);
        let mut flags = CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC;
        if node.folder {
            flags |= CF_PLACEHOLDER_CREATE_FLAG_DISABLE_ON_DEMAND_POPULATION;
        }
        let mut info = [CF_PLACEHOLDER_CREATE_INFO { RelativeFileName: PCWSTR(name.as_ptr()), FsMetadata: metadata(node), FileIdentity: id.as_ptr() as _, FileIdentityLength: id.len() as u32, Flags: flags, ..Default::default() }];
        unsafe { CfCreatePlaceholders(&HSTRING::from(dir.as_os_str()), &mut info, CF_CREATE_FLAG_NONE, None) }.map_err(io)
    }

    fn walk(&self, dir: &Path, rel: &str, out: &mut Vec<LocalEntry>) -> Result<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if skipped(&name) || (rel.is_empty() && name.starts_with(['.', '#', '@'])) {
                continue;
            }
            // never hydrate while looking: the metadata only
            let m = e.metadata()?;
            let path = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            if m.is_dir() {
                out.push(LocalEntry { path: path.clone(), folder: true, size: 0, mtime: 0, placeholder: false });
                self.walk(&e.path(), &path, out)?;
            } else {
                let ph = m.file_attributes() & RECALL_ON_DATA_ACCESS != 0;
                out.push(LocalEntry { path, folder: false, size: m.len() as i64, mtime: mtime_ms(&m), placeholder: ph });
            }
        }
        Ok(())
    }
}

impl LocalSide for CfSide {
    fn scan(&self) -> Result<Vec<LocalEntry>> {
        let mut out = vec![];
        self.walk(&self.root, "", &mut out)?;
        Ok(out)
    }

    fn wants_content(&self, path: &str) -> bool {
        let full = self.at(path);
        match fs::metadata(&full) {
            // pinned, or already downloaded: keep it downloaded
            Ok(m) => m.file_attributes() & PINNED != 0 || m.file_attributes() & RECALL_ON_DATA_ACCESS == 0,
            // new: as its folder says
            Err(_) => full.parent().and_then(|d| fs::metadata(d).ok()).is_some_and(|m| m.file_attributes() & PINNED != 0),
        }
    }

    fn create_folder(&self, path: &str, node: &Node) -> Result<()> {
        if self.at(path).is_dir() {
            return Ok(());
        }
        self.placeholder(path, node)
    }

    fn put_file(&self, path: &str, node: &Node, fill: Option<Fill>) -> Result<(i64, i64)> {
        let dest = self.at(path);
        let id = identity(node);
        match fill {
            None => {
                let is_placeholder = fs::metadata(&dest).is_ok_and(|m| m.file_attributes() & REPARSE_POINT != 0);
                if is_placeholder {
                    let h = self.handle(path)?;
                    let meta = metadata(node);
                    unsafe { CfUpdatePlaceholder(HANDLE(h.as_raw_handle()), Some(&meta), Some(id.as_ptr() as _), id.len() as u32, None, CF_UPDATE_FLAG_MARK_IN_SYNC | CF_UPDATE_FLAG_DEHYDRATE, None, None) }.map_err(io)?;
                } else {
                    if dest.exists() {
                        fs::remove_file(&dest)?;
                    }
                    self.placeholder(path, node)?;
                }
            }
            Some(fill) => {
                let dir = dest.parent().unwrap_or(&self.root).to_path_buf();
                let part = dir.join(format!(".ownwing-{}.part", node.id));
                {
                    let mut f = fs::File::create(&part)?;
                    fill(&mut f)?;
                    f.set_modified(UNIX_EPOCH + Duration::from_millis(node.mtime.max(0) as u64))?;
                }
                if dest.exists() {
                    fs::remove_file(&dest)?;
                }
                fs::rename(&part, &dest)?;
                let h = self.handle(path)?;
                unsafe { CfConvertToPlaceholder(HANDLE(h.as_raw_handle()), Some(id.as_ptr() as _), id.len() as u32, CF_CONVERT_FLAG_MARK_IN_SYNC, None, None) }.map_err(io)?;
            }
        }
        self.stat(path)
    }

    fn remove(&self, path: &str, folder: bool) -> Result<()> {
        let p = self.at(path);
        let r = if folder { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        match r {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => Ok(r?),
        }
    }

    fn rename(&self, from: &str, to: &str) -> Result<()> {
        fs::rename(self.at(from), self.at(to))?;
        Ok(())
    }

    fn open(&self, path: &str) -> Result<(Box<dyn ReadSeekSend>, u64, i64)> {
        let f = fs::File::open(self.at(path))?;
        let m = f.metadata()?;
        Ok((Box::new(f), m.len(), mtime_ms(&m)))
    }

    fn mark_synced(&self, path: &str, node: &Node) -> Result<(i64, i64)> {
        let h = self.handle(path)?;
        let id = identity(node);
        let raw = HANDLE(h.as_raw_handle());
        let is_placeholder = h.metadata()?.file_attributes() & REPARSE_POINT != 0;
        if is_placeholder {
            unsafe { CfUpdatePlaceholder(raw, None, Some(id.as_ptr() as _), id.len() as u32, None, CF_UPDATE_FLAG_MARK_IN_SYNC, None, None) }.map_err(io)?;
        } else {
            unsafe { CfConvertToPlaceholder(raw, Some(id.as_ptr() as _), id.len() as u32, CF_CONVERT_FLAG_MARK_IN_SYNC, None, None) }.map_err(io)?;
        }
        drop(h);
        self.stat(path)
    }
}
