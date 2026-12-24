//! Settings file and the Windows "start with the system" entry.
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "Eco";
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, PartialEq)]
pub struct Config {
    pub server: String,
    /// Empty means automatic: the VB-CABLE device when installed.
    pub source: String,
    pub send: bool,
    /// Mute this computer while sending.
    pub only: bool,
    /// Server buffer in ms; 0 is automatic.
    pub delay: u8,
    pub tray: bool,
    pub background: bool,
}

pub fn dir(var: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join("Eco")
}

impl Config {
    pub fn load() -> Self {
        let mut c = Config {
            server: String::new(),
            source: String::new(),
            send: false,
            only: true,
            delay: 0,
            tray: true,
            background: true,
        };
        let text = std::fs::read_to_string(dir("APPDATA").join("config.txt")).unwrap_or_default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            c.set(key, value);
        }
        c
    }

    pub fn set(&mut self, key: &str, value: &str) {
        let on = value == "1";
        match key {
            "server" if value.parse::<std::net::Ipv4Addr>().is_ok() => self.server = value.into(),
            "source" => self.source = value.into(),
            "send" => self.send = on,
            "only" => self.only = on,
            "delay" => self.delay = value.parse().unwrap_or(0),
            "tray" => self.tray = on,
            "background" => self.background = on,
            _ => {}
        }
    }

    pub fn save(&self) {
        let dir = dir("APPDATA");
        let _ = std::fs::create_dir_all(&dir);
        let b = |v: bool| if v { "1" } else { "0" };
        let text = format!(
            "server={}\nsource={}\nsend={}\nonly={}\ndelay={}\ntray={}\nbackground={}\n",
            self.server, self.source, b(self.send), b(self.only), self.delay, b(self.tray), b(self.background)
        );
        let _ = std::fs::write(dir.join("config.txt"), text);
    }
}

fn reg(args: &[&str]) -> bool {
    Command::new("reg")
        .args(args)
        .creation_flags(NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

pub fn autostart() -> bool {
    reg(&["query", RUN_KEY, "/v", RUN_NAME])
}

/// Copies the program to a stable folder and registers that copy.
pub fn set_autostart(on: bool) {
    if !on {
        reg(&["delete", RUN_KEY, "/v", RUN_NAME, "/f"]);
        return;
    }
    let Ok(current) = std::env::current_exe() else { return };
    let folder = dir("LOCALAPPDATA");
    let installed = current.with_file_name("unins000.exe").exists();
    let target = if installed { current.clone() } else { folder.join("eco.exe") };
    if current != target {
        let _ = std::fs::create_dir_all(&folder);
        if std::fs::copy(&current, &target).is_err() && !target.exists() {
            return;
        }
    }
    let command = format!("\"{}\" --boot", target.display());
    reg(&["add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &command, "/f"]);
}
