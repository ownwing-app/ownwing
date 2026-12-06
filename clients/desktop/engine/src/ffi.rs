//! The C ABI the Mac app and its File Provider call (`include/ownwing_sync.h`): a handle, one call
//! with JSON in and out, and the keychain as callbacks. JSON keeps the surface to four functions;
//! the calls are few and small (a file's bytes go through paths, never through JSON).
//!
//! Every answer is `{"ok": <value>}` or `{"error": {"code", "message"}}` (`Error::code`).
use std::ffi::{CStr, CString, c_char, c_void};
use std::fs::File;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::app::{Client, Config};
use crate::auth::SecretStore;
use crate::http::Ureq;
use crate::{Error, Result};

/// The keychain, from the app: `get` answers a string the app allocated (freed with `free`) or NULL.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OwSecretStore {
    pub ctx: *mut c_void,
    pub get: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char>,
    pub set: Option<unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> bool>,
    pub remove: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> bool>,
    pub free: Option<unsafe extern "C" fn(*mut c_void, *mut c_char)>,
}

// the app promises its callbacks may be called from any thread
unsafe impl Send for OwSecretStore {}
unsafe impl Sync for OwSecretStore {}

impl SecretStore for OwSecretStore {
    fn get(&self, key: &str) -> Option<String> {
        let k = CString::new(key).ok()?;
        let p = unsafe { (self.get?)(self.ctx, k.as_ptr()) };
        if p.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        if let Some(f) = self.free {
            unsafe { f(self.ctx, p) };
        }
        Some(s)
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        let (k, v) = (CString::new(key).map_err(|e| Error::Protocol(e.to_string()))?, CString::new(value).map_err(|e| Error::Protocol(e.to_string()))?);
        match self.set.map(|f| unsafe { f(self.ctx, k.as_ptr(), v.as_ptr()) }) {
            Some(true) => Ok(()),
            _ => Err(Error::Io(std::io::Error::other("the keychain refused the token"))),
        }
    }

    fn delete(&self, key: &str) -> Result<()> {
        let k = CString::new(key).map_err(|e| Error::Protocol(e.to_string()))?;
        if let Some(f) = self.remove {
            unsafe { f(self.ctx, k.as_ptr()) };
        }
        Ok(())
    }
}

pub struct OwEngine {
    client: Client,
}

fn out(r: Result<Value>) -> *mut c_char {
    let v = match r {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": { "code": e.code(), "message": e.to_string() } }),
    };
    CString::new(v.to_string()).unwrap_or_default().into_raw()
}

unsafe fn text<'a>(p: *const c_char) -> &'a str {
    if p.is_null() { "" } else { unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("") }
}

/// A handle for one account. `config_json`: `app::Config` (camelCase). NULL when it doesn't parse.
///
/// # Safety
/// `config_json` is a NUL-terminated string; `store`'s callbacks stay valid while the handle lives.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ow_engine_new(config_json: *const c_char, store: OwSecretStore) -> *mut OwEngine {
    let Ok(cfg) = serde_json::from_str::<Config>(unsafe { text(config_json) }) else { return std::ptr::null_mut() };
    let client = Client::new(cfg, Arc::new(Ureq::new(concat!("OwnWing-desktop/", env!("CARGO_PKG_VERSION")))), Arc::new(store));
    Box::into_raw(Box::new(OwEngine { client }))
}

/// # Safety
/// `e` came from `ow_engine_new` and isn't used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ow_engine_free(e: *mut OwEngine) {
    if !e.is_null() {
        drop(unsafe { Box::from_raw(e) });
    }
}

/// # Safety
/// `s` came from `ow_engine_call`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ow_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

/// One call: `method` and its JSON arguments → a JSON answer the caller frees with `ow_string_free`.
/// It may block (network); call it off the main thread. Methods: see `call`.
///
/// # Safety
/// `e` is a live handle; `method` and `args_json` are NUL-terminated strings (args may be NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ow_engine_call(e: *mut OwEngine, method: *const c_char, args_json: *const c_char) -> *mut c_char {
    let Some(e) = (unsafe { e.as_ref() }) else { return out(Err(Error::Protocol("no engine".into()))) };
    let args: Value = serde_json::from_str(unsafe { text(args_json) }).unwrap_or(Value::Null);
    out(call(&e.client, unsafe { text(method) }, &args))
}

fn node_json(n: &crate::files::Node) -> Value {
    serde_json::to_value(n).unwrap_or_default()
}

fn int(a: &Value, k: &str) -> Result<i64> {
    a[k].as_i64().ok_or_else(|| Error::Protocol(format!("{k} is required")))
}

/// A local file to upload: (reader, size, mtime ms).
fn source(path: &str) -> Result<(File, u64, i64)> {
    let f = File::open(path)?;
    let m = f.metadata()?;
    let mtime = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or_else(crate::now_ms);
    Ok((f, m.len(), mtime))
}

/// Follows Files' change stream until it ends (blocks): after each change the mirror is brought up
/// to date and, when something changed, `changed(ctx)` is called (the Mac signals its File Provider).
/// Answers like `ow_engine_call`; call it again (after a pause) to reconnect.
///
/// # Safety
/// `e` is a live handle; `changed` may be called from this thread with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ow_engine_watch(e: *mut OwEngine, changed: Option<unsafe extern "C" fn(*mut c_void)>, ctx: *mut c_void) -> *mut c_char {
    let Some(e) = (unsafe { e.as_ref() }) else { return out(Err(Error::Protocol("no engine".into()))) };
    out(e.client.engine().and_then(|engine| {
        engine.files.events(&mut |ev| {
            match ev {
                crate::files::Event::Hello => engine.note_all(),
                crate::files::Event::Changed(f) => engine.note_changed(&f),
            }
            if engine.refresh_remote().is_ok_and(|n| n > 0)
                && let Some(f) = changed
            {
                unsafe { f(ctx) };
            }
            true
        })?;
        Ok(json!({}))
    }))
}

/// The methods, shared by the C ABI and its tests.
///
/// | method | args | answer |
/// |---|---|---|
/// | `status` | — | `{signedIn, paused, excluded, anchor}` |
/// | `signin.begin` | `{redirectUri}` | `{url}` (open it in the browser) |
/// | `signin.finish` | `{callback}` | `{}` |
/// | `signout` | — | `{}` |
/// | `refresh` | — | `{changed}` (the mirror brought up to date) |
/// | `noteChanged` | `{folders}` | `{}` (from the change stream) |
/// | `events` | — | blocks on Files' change stream, refreshing on each change; `{}` when it ends |
/// | `item` / `children` | `{id}` | a node / `[node]` from the mirror |
/// | `list` | `{id}` | `[node]`: the folder listed now (the folders left out taken away) |
/// | `changes` | `{anchor}` | `{changed:[node], gone:[id], anchor}` |
/// | `download` | `{id, path}` | `{bytes}` (the file written at `path`) |
/// | `create` | `{parent, name, path?}` | node (a folder, or the file at `path` uploaded) |
/// | `modify` | `{id, baseVer, name?, parent?, path?}` | node |
/// | `delete` | `{id, baseVer?}` | `{deleted}` (false: it changed there and stays) |
/// | `pause` / `resume` | — | `{}` |
/// | `exclude` | `{ids}` | `{}` (the folders left out) |
pub fn call(c: &Client, method: &str, a: &Value) -> Result<Value> {
    match method {
        "status" => {
            let e = c.engine().ok();
            Ok(json!({
                "signedIn": c.signed_in(),
                "paused": e.as_ref().is_some_and(|e| e.paused()),
                "excluded": e.as_ref().and_then(|e| e.db.excluded().ok()).unwrap_or_default(),
                "anchor": e.as_ref().and_then(|e| e.db.anchor().ok()).unwrap_or(0),
            }))
        }
        "signin.begin" => Ok(json!({ "url": c.begin(a["redirectUri"].as_str().unwrap_or(crate::auth::MAC_REDIRECT)) })),
        "signin.finish" => c.finish(a["callback"].as_str().unwrap_or("")).map(|_| json!({})),
        "signout" => c.sign_out().map(|_| json!({})),
        _ => {
            let e = c.engine()?;
            match method {
                "refresh" => Ok(json!({ "changed": e.refresh_remote()? })),
                "noteChanged" => {
                    let f: Vec<i64> = a["folders"].as_array().map(|v| v.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
                    e.note_changed(&f);
                    Ok(json!({}))
                }
                "events" => {
                    e.files.events(&mut |ev| {
                        match ev {
                            crate::files::Event::Hello => e.note_all(),
                            crate::files::Event::Changed(f) => e.note_changed(&f),
                        }
                        let _ = e.refresh_remote();
                        true
                    })?;
                    Ok(json!({}))
                }
                "item" => e.db.remote(int(a, "id")?)?.map(|n| node_json(&n)).ok_or(Error::Http { status: 404, message: "not here".into() }),
                "children" => Ok(Value::Array(e.db.remote_children(int(a, "id")?)?.iter().map(node_json).collect())),
                "list" => Ok(Value::Array(e.refresh_folder(int(a, "id")?)?.iter().map(node_json).collect())),
                "changes" => {
                    let (changed, gone, anchor) = e.db.changes_since(a["anchor"].as_i64().unwrap_or(0))?;
                    Ok(json!({ "changed": changed, "gone": gone, "anchor": anchor }))
                }
                "download" => {
                    let path = a["path"].as_str().ok_or_else(|| Error::Protocol("path is required".into()))?;
                    let mut f = File::create(path)?;
                    Ok(json!({ "bytes": e.download(int(a, "id")?, 0, None, &mut f)? }))
                }
                "create" => {
                    let (parent, name) = (int(a, "parent")?, a["name"].as_str().unwrap_or(""));
                    let n = match a["path"].as_str() {
                        Some(p) => {
                            let (mut f, size, mtime) = source(p)?;
                            e.create_item(parent, name, Some((&mut f, size, mtime)))?
                        }
                        None => e.create_item(parent, name, None)?,
                    };
                    Ok(node_json(&n))
                }
                "modify" => {
                    let id = int(a, "id")?;
                    let base = a["baseVer"].as_str().unwrap_or("");
                    let n = match a["path"].as_str() {
                        Some(p) => {
                            let (mut f, size, mtime) = source(p)?;
                            e.modify_item(id, base, a["name"].as_str(), a["parent"].as_i64(), Some((&mut f, size, mtime)))?
                        }
                        None => e.modify_item(id, base, a["name"].as_str(), a["parent"].as_i64(), None)?,
                    };
                    Ok(node_json(&n))
                }
                "delete" => Ok(json!({ "deleted": e.delete_item(int(a, "id")?, a["baseVer"].as_str())? })),
                "pause" => e.pause().map(|_| json!({})),
                "resume" => e.resume().map(|_| json!({})),
                "exclude" => {
                    let ids: Vec<i64> = a["ids"].as_array().map(|v| v.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
                    e.set_excluded(&ids).map(|_| json!({}))
                }
                _ => Err(Error::Protocol(format!("unknown method {method}"))),
            }
        }
    }
}
