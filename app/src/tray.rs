//! Notification-area icon with plain Win32 calls.
use crate::config::Config;
use std::mem::{size_of, zeroed};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const MESSAGE: u32 = WM_APP + 1;
pub const OPEN: i32 = 1;
pub const SEND: i32 = 2;
pub const QUIT: i32 = 3;
/// The first server; the others follow.
pub const SERVER: i32 = 100;

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The icon embedded in the executable, at the size the notification area asks for.
pub fn icon() -> HICON {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON).max(16);
        LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as _, IMAGE_ICON, size, size, LR_SHARED)
    }
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { zeroed() };
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = window;
    d.uID = 1;
    d
}

pub fn show(window: HWND) {
    let mut d = data(window);
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = MESSAGE;
    d.hIcon = icon();
    let tip = wide("Eco");
    d.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe { Shell_NotifyIconW(NIM_ADD, &d) };
}

pub fn hide(window: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data(window)) };
}

/// Shows the menu at the pointer and returns the chosen entry (0 if none).
pub fn menu(window: HWND, config: &Config) -> i32 {
    unsafe {
        let menu = CreatePopupMenu();
        let checked = if config.send { MF_CHECKED } else { 0 };
        AppendMenuW(menu, MF_STRING, OPEN as usize, wide("Abrir").as_ptr());
        AppendMenuW(menu, MF_STRING | checked, SEND as usize, wide("Enviar som").as_ptr());
        if config.servers.len() > 1 {
            let list = CreatePopupMenu(); // destroyed together with the menu
            for (i, server) in config.servers.iter().enumerate() {
                let checked = if server.ip == config.server { MF_CHECKED } else { 0 };
                let name = wide(&server.name.replace('&', "&&")); // a single & marks a shortcut
                AppendMenuW(list, MF_STRING | checked, SERVER as usize + i, name.as_ptr());
            }
            AppendMenuW(menu, MF_POPUP, list as usize, wide("Servidor").as_ptr());
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, QUIT as usize, wide("Sair").as_ptr());
        let mut point: POINT = zeroed();
        GetCursorPos(&mut point);
        SetForegroundWindow(window);
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, 0, window, std::ptr::null());
        DestroyMenu(menu);
        choice
    }
}
