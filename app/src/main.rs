//! "Eco": sends this computer's sound to a speaker elsewhere on the local network.
#![windows_subsystem = "windows"]

mod audio;
mod config;
mod mute;
mod reach;
mod tray;
mod web;
mod window;

use config::Config;
use std::cell::RefCell;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const HOST: &str = "127.0.0.1:47810";

pub struct Shared {
    pub config: Mutex<Config>,
    /// Why nothing is being sent, or which device is in use.
    pub note: Mutex<String>,
    pub devices: Mutex<Vec<String>>,
    pub reach: Mutex<reach::Reach>,
    pub quit: AtomicBool,
    pub open: AtomicBool,
    /// Cached so the window does not run `reg` on every refresh.
    pub autostart: AtomicBool,
}

impl Shared {
    /// Writes the settings without holding them: a busy disk must not delay the timer that reads them.
    pub fn save(&self) {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock();
        let config = self.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
        config.save();
    }
}

struct App {
    shared: Arc<Shared>,
    sender: Option<audio::Sender>,
    applied: Option<Config>,
    checked: Instant,
    tray: bool,
    muted: Option<String>,
    /// Since when there is no route to the server.
    offline: Option<Instant>,
    /// The server has not answered for a while.
    silent: bool,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

pub fn open_url(url: &str) {
    let _ = std::process::Command::new("explorer").arg(url).spawn();
}

/// Makes the tray icon and the audio stream match the settings.
fn apply(app: &mut App, window: HWND) {
    let config = app.shared.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if config.tray != app.tray {
        if config.tray { tray::show(window) } else { tray::hide(window) }
        app.tray = config.tray;
    }
    let failed = app.sender.as_ref().is_some_and(|s| s.failed.load(Ordering::SeqCst));
    let (silent, lost) = {
        let reach = app.shared.reach.lock().unwrap_or_else(|e| e.into_inner());
        (reach.silent(&config.server, Instant::now()), reach.lost(&config.server))
    };
    let dead = app.sender.as_mut().is_some_and(|s| s.dead());
    let lost = app.sender.as_ref().is_some_and(|s| s.lost(lost));
    if app.applied.as_ref() == Some(&config) && !failed && !dead && !lost && silent == app.silent && app.checked.elapsed() < Duration::from_secs(3) {
        return;
    }
    let changed = app.applied.as_ref().is_none_or(|a| a.server != config.server || a.delay != config.delay);
    app.checked = Instant::now();
    app.silent = silent;
    *app.shared.devices.lock().unwrap_or_else(|e| e.into_inner()) = audio::outputs();
    let wanted = if config.send && !config.server.is_empty() { audio::resolve(&config.source) } else { None };
    let route = wanted.as_ref().and_then(|_| audio::route(&config.server));
    app.offline = if wanted.is_some() && route.is_none() { app.offline.or_else(|| Some(Instant::now())) } else { None };
    let stale = app.sender.as_ref().is_some_and(|s| s.stale(route));
    let reasons = [(failed, "a captura deu erro"), (dead, "a captura parou sem avisar"), (lost, "o som não chegava no servidor"), (stale, "a rede mudou")];
    if let Some((_, reason)) = reasons.iter().find(|(is, _)| *is && app.sender.is_some()) {
        config::log(reason);
    }
    if failed || dead || lost || changed || stale || wanted.as_deref() != app.sender.as_ref().map(|s| s.device.as_str()) {
        app.sender = None;
    }
    let note = match (&app.sender, wanted) {
        (Some(sender), _) if sender.blocked.load(Ordering::Relaxed) => "O Windows não conseguiu enviar o som. Tentando de novo".into(),
        (Some(_), _) if silent => "O servidor não responde. Tentando de novo".into(),
        (Some(sender), _) => format!("Enviando o som de {}", sender.device),
        (None, Some(_)) if route.is_none() => "Esperando a rede. O envio volta sozinho".into(),
        (None, Some(device)) => match audio::start(&device, &config.server, config.delay) {
            Ok(sender) => {
                app.sender = Some(sender);
                format!("Enviando o som de {device}")
            }
            Err(e) => format!("Não consegui capturar {device}: {e}"),
        },
        (None, None) if !config.send => "Envio desligado".into(),
        (None, None) if config.server.is_empty() => "Informe o endereço do servidor".into(),
        (None, None) if config.source.is_empty() => "Nenhuma saída de som neste PC".into(),
        (None, None) => "O dispositivo escolhido não está ligado".into(),
    };
    // Mute only the device being captured, and only when it is the one the user would hear.
    let sending = app.sender.as_ref().map(|s| s.device.clone());
    let device = reach::mute(sending, app.muted.clone(), app.offline.map(|t| t.elapsed()), silent);
    let wanted_mute = device.filter(|name| {
        config.only && !name.starts_with("CABLE") && audio::default_output().as_ref() == Some(name)
    });
    if wanted_mute != app.muted {
        mute::restore();
        if wanted_mute.is_some() {
            mute::mute();
        }
        app.muted = wanted_mute;
    }
    *app.shared.note.lock().unwrap_or_else(|e| e.into_inner()) = note;
    app.applied = Some(config);
}

fn choose(app: &App, servers: &[config::Server], choice: i32) {
    match choice {
        tray::OPEN => app.shared.open.store(true, Ordering::SeqCst),
        tray::SEND => {
            let mut c = app.shared.config.lock().unwrap_or_else(|e| e.into_inner());
            c.send = !c.send;
            drop(c);
            app.shared.save();
        }
        tray::QUIT => app.shared.quit.store(true, Ordering::SeqCst),
        _ => {
            if let Some(server) = servers.get((choice - tray::SERVER) as usize) {
                let done = app.shared.config.lock().unwrap_or_else(|e| e.into_inner()).manage("select", &server.ip);
                if done.is_ok() {
                    app.shared.save();
                }
            }
        }
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_TIMER => {
            // Outside the borrow: creating the window runs a nested message loop.
            let open = APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.shared.open.swap(false, Ordering::SeqCst)));
            if open {
                window::open();
            }
            APP.with_borrow_mut(|app| {
                if let Some(app) = app {
                    apply(app, window);
                    if app.shared.quit.load(Ordering::SeqCst) {
                        mute::restore();
                        tray::hide(window);
                        unsafe { PostQuitMessage(0) };
                    }
                }
            });
            0
        }
        WM_ENDSESSION => {
            if w != 0 {
                mute::restore();
            }
            0
        }
        tray::MESSAGE => {
            match l as u32 {
                WM_LBUTTONUP => window::open(),
                WM_RBUTTONUP => {
                    // The menu runs its own message loop, so no borrow is held while it is open.
                    let config = APP.with_borrow(|a| {
                        a.as_ref().map(|a| a.shared.config.lock().unwrap_or_else(|e| e.into_inner()).clone())
                    });
                    let Some(config) = config else { return 0 };
                    let choice = tray::menu(window, &config);
                    APP.with_borrow(|a| {
                        if let Some(a) = a {
                            choose(a, &config.servers, choice);
                        }
                    });
                }
                _ => {}
            }
            0
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn request(line: &str) {
    if let Ok(mut s) = TcpStream::connect(HOST) {
        let request = format!("{line} HTTP/1.1\r\nHost: {HOST}\r\nX-Caixa: 1\r\n\r\n");
        let _ = s.write_all(request.as_bytes());
    }
}

fn main() {
    if std::env::args().any(|a| a == "--quit") {
        request("POST /api/app?quit=1");
        std::thread::sleep(Duration::from_millis(1500));
        return;
    }
    let boot = std::env::args().any(|a| a == "--boot");
    let Ok(listener) = TcpListener::bind(HOST) else {
        // Already running: ask that copy to open its window.
        request("POST /api/app?open=1");
        std::thread::sleep(Duration::from_millis(300));
        return;
    };
    mute::restore(); // left muted by a previous run that did not exit cleanly
    let config = Config::load();
    let show = !boot || !config.background;
    let shared = Arc::new(Shared {
        config: Mutex::new(config),
        note: Mutex::default(),
        devices: Mutex::new(audio::outputs()),
        reach: Mutex::default(),
        quit: AtomicBool::new(false),
        open: AtomicBool::new(show),
        autostart: AtomicBool::new(config::autostart()),
    });
    web::serve(listener, shared.clone(), HOST.into());
    reach::watch(shared.clone());
    APP.set(Some(App { shared, sender: None, applied: None, checked: Instant::now(), tray: false, muted: None, offline: None, silent: false }));

    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(std::ptr::null());
        let class = tray::wide("Eco");
        let mut definition: WNDCLASSW = std::mem::zeroed();
        definition.lpfnWndProc = Some(procedure);
        definition.hInstance = instance;
        definition.lpszClassName = class.as_ptr();
        RegisterClassW(&definition);
        let window = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0,
            std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
        SetTimer(window, 1, 500, None);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}
