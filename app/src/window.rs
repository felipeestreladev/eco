//! Native settings window (WebView2): no browser, no extensions. It only exists while open.
use crate::{config, tray, HOST};
use std::cell::{Cell, RefCell};
use std::num::NonZeroIsize;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::CreateSolidBrush;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use wry::{WebContext, WebView, WebViewBuilder};

struct Parent(HWND);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = Win32WindowHandle::new(NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?);
        // SAFETY: the window outlives the webview, which is dropped on WM_DESTROY.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

thread_local! {
    static OPEN: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static VIEW: RefCell<Option<(WebView, Box<WebContext>)>> = const { RefCell::new(None) };
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_DESTROY {
        OPEN.set(std::ptr::null_mut());
        let view = VIEW.take();
        drop(view);
        return 0;
    }
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Opens the window, or brings the existing one to the front.
pub fn open() {
    let current = OPEN.get();
    if !current.is_null() {
        unsafe {
            ShowWindow(current, SW_RESTORE);
            SetForegroundWindow(current);
        }
        return;
    }
    let window = unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = tray::wide("EcoWindow");
        let mut definition: WNDCLASSW = std::mem::zeroed();
        definition.lpfnWndProc = Some(procedure);
        definition.hInstance = instance;
        definition.lpszClassName = class.as_ptr();
        definition.hIcon = tray::icon();
        definition.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        definition.hbrBackground = CreateSolidBrush(0x00FF_F8F4); // mist, avoids a white flash
        RegisterClassW(&definition);
        let dpi = GetDpiForSystem() as i32;
        let mut screen: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut screen).cast(), 0);
        let width = 500 * dpi / 96;
        let height = (900 * dpi / 96).min(screen.bottom - screen.top);
        CreateWindowExW(0, class.as_ptr(), tray::wide("Eco").as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            screen.left + (screen.right - screen.left - width) / 2,
            screen.top + (screen.bottom - screen.top - height) / 2,
            width, height, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null())
    };
    if window.is_null() {
        return;
    }
    // Set before building: WebView2 pumps messages while it starts, so a second click can arrive.
    OPEN.set(window);
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        // Title bar and taskbar each load their own size, so neither is scaled up.
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetrics(metric) * GetDpiForSystem() as i32 / 96;
            let size = if kind == ICON_BIG { size.max(64) } else { size };
            let icon = LoadImageW(instance, 1 as _, IMAGE_ICON, size, size, LR_SHARED);
            SendMessageW(window, WM_SETICON, kind as usize, icon as isize);
        }
    }
    let mut context = Box::new(WebContext::new(Some(config::dir("LOCALAPPDATA").join("webview"))));
    let built = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(format!("http://{HOST}/"))
        .with_devtools(false)
        .build(&Parent(window));
    match built {
        Ok(view) if OPEN.get() == window => {
            let _ = view.focus();
            VIEW.set(Some((view, context)));
            unsafe { SetForegroundWindow(window) };
        }
        Ok(_) => {}
        Err(_) => {
            // No WebView2 runtime: fall back to the default browser.
            unsafe { DestroyWindow(window) };
            crate::open_url(&format!("http://{HOST}/"));
        }
    }
}
