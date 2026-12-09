//! The notification-area icon and its menu, the one hidden window that owns them, the single-instance
//! check, and the message loop (Settings' window is served by it too).
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::app::{self, WM_STATE};
use crate::logic::{Item, menu_items};
use crate::texts::{status_line, tooltip};
use crate::words::t;
use crate::settings;

const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_SETTINGS: u32 = WM_APP + 2;
const CLASS: PCWSTR = w!("OwnWingDriveTray");

fn id(item: Item) -> usize {
    match item {
        Item::Status => 1,
        Item::Open => 2,
        Item::Connect => 3,
        Item::Disconnect => 4,
        Item::SignIn => 5,
        Item::Settings => 6,
        Item::Quit => 7,
        Item::Separator => 0,
    }
}

fn label(item: Item, status: &str) -> String {
    match item {
        Item::Status => status.to_string(),
        Item::Open => t("drive.menu.open", "Open in File Explorer"),
        Item::Connect => t("drive.menu.connect", "Connect"),
        Item::Disconnect => t("drive.menu.disconnect", "Disconnect"),
        Item::SignIn => t("drive.menu.signin", "Sign in…"),
        Item::Settings => t("drive.menu.settings", "Settings…"),
        Item::Quit => t("drive.menu.quit", "Quit OwnWing Drive"),
        Item::Separator => String::new(),
    }
}

fn show_menu(hwnd: HWND) {
    app::check_drive();
    let (settings, status) = app::snapshot();
    let line = status_line(&status, &settings.username);
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for item in menu_items(&status) {
            let _ = match item {
                Item::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                Item::Status => AppendMenuW(menu, MF_STRING | MF_GRAYED, id(item), &HSTRING::from(label(item, &line))),
                _ => AppendMenuW(menu, MF_STRING, id(item), &HSTRING::from(label(item, &line))),
            };
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, None, hwnd, None).0 as usize;
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        match cmd {
            c if c == id(Item::Open) => app::open_drive(),
            c if c == id(Item::Connect) => app::connect(),
            c if c == id(Item::Disconnect) => app::disconnect(),
            c if c == id(Item::SignIn) => app::sign_in(),
            c if c == id(Item::Settings) => settings::show(),
            c if c == id(Item::Quit) => {
                app::quit();
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let (settings, status) = app::snapshot();
    let mut nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_TRAY, ..Default::default() };
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let small = LoadImageW(Some(module.into()), crate::winutil::icon_resource(), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR);
        nid.hIcon = small.map(|h| HICON(h.0)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
    }
    for (i, c) in tooltip(&status, &settings.username).encode_utf16().take(127).enumerate() {
        nid.szTip[i] = c;
    }
    nid
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    match msg {
        WM_TRAY => {
            match (lparam.0 & 0xffff) as u32 {
                WM_LBUTTONUP if app::is_connected() => {
                    app::check_drive();
                    if app::is_connected() {
                        app::open_drive();
                    } else {
                        show_menu(hwnd);
                    }
                }
                WM_LBUTTONUP | WM_RBUTTONUP => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_STATE => {
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon_data(hwnd)) };
            settings::state_changed();
            LRESULT(0)
        }
        WM_SHOW_SETTINGS => {
            settings::show();
            LRESULT(0)
        }
        WM_CREATE => {
            TASKBAR_CREATED.store(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }, std::sync::atomic::Ordering::SeqCst);
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        m if m != 0 && m == TASKBAR_CREATED.load(std::sync::atomic::Ordering::SeqCst) => {
            // Explorer restarted: the icon is gone, put it back
            let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &icon_data(hwnd)) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn run() {
    unsafe {
        // one instance: a second start asks the first to show Settings
        let _single = CreateMutexW(None, false, w!("Local\\OwnWingDrive"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(first) = FindWindowW(CLASS, PCWSTR::null()) {
                let _ = PostMessageW(Some(first), WM_SHOW_SETTINGS, WPARAM(0), LPARAM(0));
            }
            return;
        }
        app::init();
        let Ok(module) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&wc);
        // a window nobody sees, not a message-only one: only those get "TaskbarCreated"
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("OwnWing Drive"), WS_POPUP, 0, 0, 0, 0, None, None, Some(module.into()), None) else { return };
        app::set_tray(hwnd);
        let nid = icon_data(hwnd);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        app::startup();
        if !app::snapshot().0.signed_in() {
            settings::show();
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if settings::dialog_message(&msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
    }
}
