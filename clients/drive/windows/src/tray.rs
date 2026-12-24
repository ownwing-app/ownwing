//! The notification-area icon and its menu (its head drawn here on Files' paint, the rest Windows' own), the one hidden window that owns them, the single-instance
//! check, and the message loop (Settings' window is served by it too).
use windows::Win32::Foundation::{COLORREF, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, CreateSolidBrush, DT_END_ELLIPSIS, DT_NOPREFIX, DT_RTLREADING, DT_SINGLELINE, DeleteObject, DrawTextW, FillRect, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODT_MENU};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, SystemParametersInfoForDpi};
use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::app::{self, WM_STATE};
use crate::logic::{Item, menu_items};
use crate::texts::{status_line, tooltip};
use crate::words::t;
use crate::settings;

const WM_TRAY: u32 = WM_APP + 1;
pub const WM_SHOW_SETTINGS: u32 = WM_APP + 2;
const CLASS: PCWSTR = w!("OwnWingDriveTray");

fn id(item: Item) -> usize {
    match item {
        Item::Status => 1,
        Item::Open => 2,
        Item::OpenWeb => 3,
        Item::Pause => 4,
        Item::Resume => 5,
        Item::SignIn => 6,
        Item::Settings => 7,
        Item::Quit => 8,
        Item::Separator => 0,
    }
}

fn label(item: Item, status: &str) -> String {
    match item {
        Item::Status => status.to_string(),
        Item::Open => t("drive.menu.open", "Open in File Explorer"),
        Item::OpenWeb => t("drive.menu.web", "Open Files on the web"),
        Item::Pause => t("drive.menu.pause", "Pause syncing"),
        Item::Resume => t("drive.menu.resume", "Resume syncing"),
        Item::SignIn => t("drive.menu.signin", "Sign in…"),
        Item::Settings => t("drive.menu.settings", "Settings…"),
        Item::Quit => t("drive.menu.quit", "Quit OwnWing Drive"),
        Item::Separator => String::new(),
    }
}

/// What a screen reader says for a menu item we draw (MSAAMENUINFO, which it finds in the item's data).
#[repr(C)]
struct Spoken {
    signature: u32,
    len: u32,
    text: PCWSTR,
}
const MSAA_MENU_SIG: u32 = 0xAA0D_F00D;

/// The menu's head: Files' paint with ink on it (docs/brand/system/tokens.mjs), in 96-dpi units.
const PAINT: COLORREF = COLORREF(0x00FF_A936);
const INK: COLORREF = COLORREF(0x003D_1814);
const HEAD_WIDTH: u32 = 268;
const HEAD_HEIGHT: u32 = 76;

/// OwnWing's logo, "OwnWing Drive" and what it is doing, on Files' paint.
unsafe fn draw_head(d: &DRAWITEMSTRUCT) {
    let dpi = unsafe { GetDpiForSystem() };
    let px = |v: i32| v * dpi as i32 / 96;
    let (_, rtl) = crate::words::page_lang();
    let (_, status) = app::snapshot();
    let r = d.rcItem;
    unsafe {
        let paint = CreateSolidBrush(PAINT);
        FillRect(d.hDC, &r, paint);
        let _ = DeleteObject(paint.into());
        let size = px(44);
        let x = if rtl { r.right - px(14) - size } else { r.left + px(14) };
        if let Ok(icon) = LoadImageW(GetModuleHandleW(None).ok().map(Into::into), crate::winutil::icon_resource(), IMAGE_ICON, size, size, LR_DEFAULTCOLOR) {
            let icon = HICON(icon.0);
            let _ = DrawIconEx(d.hDC, x, r.top + (r.bottom - r.top - size) / 2, icon, size, size, 0, None, DI_NORMAL);
            let _ = DestroyIcon(icon);
        }
        SetBkMode(d.hDC, TRANSPARENT);
        SetTextColor(d.hDC, INK);
        let mut ncm = NONCLIENTMETRICSW { cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let _ = SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, ncm.cbSize, Some(&mut ncm as *mut _ as *mut _), 0, dpi);
        let line = |text: &str, top: i32, font: LOGFONTW| {
            let f = CreateFontIndirectW(&font);
            let old = SelectObject(d.hDC, f.into());
            let mut words: Vec<u16> = text.encode_utf16().collect();
            let mut at = if rtl { RECT { left: r.left + px(12), right: x - px(12), ..r } } else { RECT { left: x + size + px(12), right: r.right - px(12), ..r } };
            at.top = r.top + px(top);
            let side = if rtl { DT_RTLREADING | windows::Win32::Graphics::Gdi::DT_RIGHT } else { Default::default() };
            DrawTextW(d.hDC, &mut words, &mut at, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | side);
            SelectObject(d.hDC, old);
            let _ = DeleteObject(f.into());
        };
        let base = ncm.lfMessageFont;
        line("OwnWing Drive", 16, LOGFONTW { lfHeight: base.lfHeight * 5 / 4, lfWeight: 800, ..base });
        line(&status_line(&status), 41, base);
    }
}

fn show_menu(hwnd: HWND) {
    let (_, status) = app::snapshot();
    let line = status_line(&status);
    let words = HSTRING::from(format!("OwnWing Drive, {line}"));
    // alive until TrackPopupMenu returns
    let spoken = Spoken { signature: MSAA_MENU_SIG, len: words.len() as u32, text: PCWSTR(words.as_ptr()) };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for item in menu_items(&status) {
            let _ = match item {
                Item::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                Item::Status => AppendMenuW(menu, MF_OWNERDRAW | MF_DISABLED, id(item), PCWSTR(&spoken as *const Spoken as *const u16)),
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
            c if c == id(Item::OpenWeb) => app::open_web(),
            c if c == id(Item::Pause) => app::set_paused(true),
            c if c == id(Item::Resume) => app::set_paused(false),
            c if c == id(Item::SignIn) => app::sign_in(),
            c if c == id(Item::Settings) => settings::show(),
            c if c == id(Item::Quit) => PostQuitMessage(0),
            _ => {}
        }
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let (_, status) = app::snapshot();
    let mut nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_TRAY, ..Default::default() };
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let small = LoadImageW(Some(module.into()), crate::winutil::icon_resource(), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR);
        nid.hIcon = small.map(|h| HICON(h.0)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
    }
    for (i, c) in tooltip(&status).encode_utf16().take(127).enumerate() {
        nid.szTip[i] = c;
    }
    nid
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    match msg {
        WM_TRAY => {
            match (lparam.0 & 0xffff) as u32 {
                // a click opens the folder (the menu when signed out); a right click is the menu
                WM_LBUTTONUP if app::is_signed_in() => app::open_drive(),
                WM_LBUTTONUP | WM_RBUTTONUP => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MEASUREITEM => {
            let m = unsafe { &mut *(lparam.0 as *mut MEASUREITEMSTRUCT) };
            if m.CtlType == ODT_MENU {
                let dpi = unsafe { GetDpiForSystem() };
                (m.itemWidth, m.itemHeight) = (HEAD_WIDTH * dpi / 96, HEAD_HEIGHT * dpi / 96);
            }
            LRESULT(1)
        }
        WM_DRAWITEM => {
            let d = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            if d.CtlType == ODT_MENU {
                unsafe { draw_head(d) };
            }
            LRESULT(1)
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
        app::shutdown();
    }
}
