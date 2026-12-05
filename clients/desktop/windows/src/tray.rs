//! The notification-area icon and its menu (the app's only window), and the two threads that keep
//! the folder in sync: a pass every 15 seconds or when Files' change stream names a folder, and the
//! change stream itself.
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use ownwing_sync::Error;
use ownwing_sync::app::{Client, Config};
use ownwing_sync::files::{Event, ROOT};
use ownwing_sync::http::Ureq;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, ShellExecuteW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::cf::{self, CfSide, ENGINE};
use crate::cred::CredStore;
use crate::signin;
use crate::words::{conflict_template, t, tf};

const WM_TRAY: u32 = WM_APP + 1;
const CMD_OPEN: usize = 2;
const CMD_PAUSE: usize = 3;
const CMD_SIGNIN: usize = 4;
const CMD_SIGNOUT: usize = 5;
const CMD_QUIT: usize = 6;
const CMD_FOLDER: usize = 100;

struct App {
    /// the sync root: %USERPROFILE%\OwnWing
    root: PathBuf,
    /// settings and the state database: %LOCALAPPDATA%\OwnWing
    data: PathBuf,
    client: Mutex<Option<Arc<Client>>>,
    status: Mutex<String>,
    wake: (Mutex<bool>, Condvar),
}

static APP: OnceLock<App> = OnceLock::new();
/// The callbacks' connection to the sync root (dropped by Windows when the process ends).
static CONNECTION: Mutex<Option<windows::Win32::Storage::CloudFilters::CF_CONNECTION_KEY>> = Mutex::new(None);

fn app() -> &'static App {
    APP.get().expect("started")
}

fn wake() {
    let (m, c) = &app().wake;
    *m.lock().unwrap() = true;
    c.notify_all();
}

fn set_status(s: String) {
    *app().status.lock().unwrap() = s;
}

fn device_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into())
}

fn client_for(id_url: &str) -> Arc<Client> {
    let a = app();
    let cfg = Config {
        id_url: id_url.into(),
        db_path: a.data.join("sync.db"),
        device_name: device_name(),
        device_kind: "windows".into(),
        conflict_template: conflict_template(),
        files_url: None,
        files_audience: "files".into(),
    };
    Arc::new(Client::new(cfg, Arc::new(Ureq::new(concat!("OwnWing-Windows/", env!("CARGO_PKG_VERSION")))), Arc::new(CredStore::new(id_url))))
}

fn saved_id_url() -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(app().data.join("settings.json")).ok()?).ok()?;
    v["idUrl"].as_str().map(str::to_string)
}

fn save_id_url(id: &str) {
    let _ = std::fs::create_dir_all(&app().data);
    let _ = std::fs::write(app().data.join("settings.json"), serde_json::json!({ "idUrl": id }).to_string());
}

/// Signed in: the sync root registered and connected, the engine where the callbacks find it.
fn start_sync(client: &Client) {
    match client.engine() {
        Ok(e) => {
            if let Err(err) = cf::register(&app().root, "OwnWing") {
                set_status(tf("desktop.status.error", "Can't set up the OwnWing folder: {error}", &[("error", &err.to_string())]));
                return;
            }
            if let Ok(key) = cf::connect(&app().root) {
                if let Some(old) = CONNECTION.lock().unwrap().replace(key) {
                    cf::disconnect(old);
                }
            }
            *ENGINE.write().unwrap() = Some(e);
            set_status(t("desktop.status.starting", "Getting your files ready…"));
            wake();
        }
        Err(Error::SignedOut) => set_status(t("desktop.status.signedout", "Not signed in")),
        Err(e) => set_status(tf("desktop.status.error", "Can't set up the OwnWing folder: {error}", &[("error", &e.to_string())])),
    }
}

fn sync_loop() {
    let side = CfSide { root: app().root.clone() };
    loop {
        let engine = ENGINE.read().unwrap().clone();
        if let Some(e) = engine {
            match e.sync_once(&side) {
                Ok(r) if r.paused => set_status(t("desktop.status.paused", "Paused")),
                Ok(r) if !r.errors.is_empty() => set_status(tf("desktop.status.problems", "{count} items couldn't sync", &[("count", &r.errors.len().to_string())])),
                Ok(_) => set_status(t("desktop.status.uptodate", "Up to date")),
                Err(Error::SignedOut) => {
                    *ENGINE.write().unwrap() = None;
                    set_status(t("desktop.status.signedout", "Not signed in"));
                }
                Err(Error::Network(_)) => set_status(t("desktop.status.offline", "Can't reach OwnWing: trying again")),
                Err(err) => set_status(err.to_string()),
            }
        }
        let (m, c) = &app().wake;
        let g = m.lock().unwrap();
        let (mut g, _) = c.wait_timeout_while(g, Duration::from_secs(15), |woken| !*woken).unwrap();
        *g = false;
    }
}

fn events_loop() {
    loop {
        let engine = ENGINE.read().unwrap().clone();
        if let Some(e) = engine {
            let _ = e.files.events(&mut |ev| {
                match ev {
                    // (re)connected: something may have been missed
                    Event::Hello => e.note_all(),
                    Event::Changed(f) => e.note_changed(&f),
                }
                wake();
                true
            });
        }
        std::thread::sleep(Duration::from_secs(10));
    }
}

fn open(target: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
}

fn sign_in() {
    std::thread::spawn(|| {
        let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
        let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
        open(&format!("http://127.0.0.1:{port}/"));
        let mut chosen: Option<Arc<Client>> = None;
        let known = saved_id_url();
        let got = signin::serve(&listener, known.as_deref(), &mut |id, redirect| {
            if !id.starts_with("https://") && !id.starts_with("http://localhost") {
                return Err(t("desktop.signin.https", "The address starts with https://"));
            }
            let c = client_for(id);
            let url = c.begin(redirect);
            chosen = Some(c);
            Ok(url)
        });
        let (Some((id, callback)), Some(c)) = (got, chosen) else { return };
        match c.finish(&callback) {
            Ok(_) => {
                save_id_url(&id);
                *app().client.lock().unwrap() = Some(c.clone());
                start_sync(&c);
            }
            Err(e) => set_status(tf("desktop.status.signinfailed", "Sign-in didn't finish: {error}", &[("error", &e.to_string())])),
        }
    });
}

fn sign_out() {
    if let Some(c) = app().client.lock().unwrap().take() {
        *ENGINE.write().unwrap() = None;
        let _ = c.sign_out();
        if let Some(key) = CONNECTION.lock().unwrap().take() {
            cf::disconnect(key);
        }
        cf::unregister(&app().root);
    }
    set_status(t("desktop.status.signedout", "Not signed in"));
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let status = app().status.lock().unwrap().clone();
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 1, &HSTRING::from(status));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let engine = ENGINE.read().unwrap().clone();
        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, &HSTRING::from(t("desktop.tray.open", "Open the OwnWing folder")));
        let mut folders = vec![];
        if let Some(e) = &engine {
            let label = if e.paused() { t("desktop.tray.resume", "Resume syncing") } else { t("desktop.tray.pause", "Pause syncing") };
            let _ = AppendMenuW(menu, MF_STRING, CMD_PAUSE, &HSTRING::from(label));
            // the folders at the top of My Drive, ticked when they sync to this PC
            if let Ok(sub) = CreatePopupMenu() {
                let excluded = e.db.excluded().unwrap_or_default();
                folders = e.db.remote_children(ROOT).unwrap_or_default().into_iter().filter(|n| n.folder).collect();
                for (i, f) in folders.iter().enumerate() {
                    let check = if excluded.contains(&f.id) { MF_UNCHECKED } else { MF_CHECKED };
                    let _ = AppendMenuW(sub, MF_STRING | check, CMD_FOLDER + i, &HSTRING::from(f.name.as_str()));
                }
                let _ = AppendMenuW(menu, MF_STRING | MF_POPUP, sub.0 as usize, &HSTRING::from(t("desktop.tray.folders", "Folders on this PC")));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_SIGNOUT, &HSTRING::from(t("desktop.tray.signout", "Sign out")));
        } else {
            let _ = AppendMenuW(menu, MF_STRING, CMD_SIGNIN, &HSTRING::from(t("desktop.tray.signin", "Sign in…")));
        }
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, &HSTRING::from(t("desktop.tray.quit", "Quit OwnWing")));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, None, hwnd, None).0 as usize;
        let _ = DestroyMenu(menu);
        match cmd {
            CMD_OPEN => open(&app().root.to_string_lossy()),
            CMD_PAUSE => {
                if let Some(e) = &engine {
                    let _ = if e.paused() { e.resume() } else { e.pause() };
                    wake();
                }
            }
            CMD_SIGNIN => sign_in(),
            CMD_SIGNOUT => sign_out(),
            CMD_QUIT => PostQuitMessage(0),
            n if n >= CMD_FOLDER && n - CMD_FOLDER < folders.len() => {
                if let Some(e) = &engine {
                    let id = folders[n - CMD_FOLDER].id;
                    let mut ex = e.db.excluded().unwrap_or_default();
                    if let Some(i) = ex.iter().position(|x| *x == id) {
                        ex.remove(i);
                    } else {
                        ex.push(id);
                    }
                    let _ = e.set_excluded(&ex);
                    wake();
                }
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        let ev = (lparam.0 & 0xffff) as u32;
        if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP {
            show_menu(hwnd);
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub fn run() {
    let home = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("C:\\"));
    let local = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| home.join("AppData\\Local"));
    let _ = APP.set(App { root: home.join("OwnWing"), data: local.join("OwnWing"), client: Mutex::new(None), status: Mutex::new(t("desktop.status.signedout", "Not signed in")), wake: (Mutex::new(false), Condvar::new()) });
    if let Some(id) = saved_id_url() {
        let c = client_for(&id);
        if c.signed_in() {
            *app().client.lock().unwrap() = Some(c.clone());
            start_sync(&c);
        }
    }
    std::thread::spawn(sync_loop);
    std::thread::spawn(events_loop);
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = w!("OwnWingTray");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("OwnWing"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None) else { return };
        let mut nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_TRAY, ..Default::default() };
        nid.hIcon = LoadIconW(Some(module.into()), PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
        for (i, c) in "OwnWing".encode_utf16().enumerate() {
            nid.szTip[i] = c;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        if app().client.lock().unwrap().is_none() {
            sign_in();
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}
