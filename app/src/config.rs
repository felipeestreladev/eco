//! Settings file and the Windows "start with the system" entry.
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use unicode_segmentation::UnicodeSegmentation;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "Eco";
const NO_WINDOW: u32 = 0x0800_0000;
/// Characters as a person counts them: an emoji with skin tone is one.
const NAME_LIMIT: usize = 24;
/// 24 of the longest emoji; keeps a request inside the 4096 bytes read by web.rs.
const NAME_BYTES: usize = 840;
const MAX_SERVERS: usize = 16;

#[derive(Clone, PartialEq, Debug)]
pub struct Server {
    pub ip: String,
    pub name: String,
}

#[derive(Clone, PartialEq)]
pub struct Config {
    /// Address of the selected server; empty when there is none.
    pub server: String,
    pub servers: Vec<Server>,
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

/// Notes why the sending was restarted, in %APPDATA%\Eco\eco.log. Starts over when it grows.
pub fn log(text: &str) {
    let path = dir("APPDATA").join("eco.log");
    let small = std::fs::metadata(&path).is_ok_and(|m| m.len() < 64 * 1024);
    let file = std::fs::OpenOptions::new().create(true).write(true).append(small).truncate(!small).open(path);
    if let Ok(mut file) = file {
        let t = unsafe {
            let mut t = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
            t
        };
        let _ = writeln!(file, "{:04}-{:02}-{:02} {:02}:{:02}:{:02} religou: {text}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    }
}

impl Config {
    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(dir("APPDATA").join("config.txt")).unwrap_or_default())
    }

    fn parse(text: &str) -> Self {
        let mut c = Config {
            server: String::new(),
            servers: Vec::new(),
            source: String::new(),
            send: false,
            only: true,
            delay: 0,
            tray: true,
            background: true,
        };
        let mut selected = "";
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "server" if valid_ip(value) => selected = value,
                "saved" => _ = c.manage("add", value), // a damaged line is skipped
                _ => c.set(key, value),
            }
        }
        // Versions up to 1.1 knew a single address, without a name.
        if !selected.is_empty() && !c.servers.iter().any(|s| s.ip == selected) {
            c.servers.insert(0, Server { ip: selected.into(), name: "Caixa".into() });
        }
        if !selected.is_empty() {
            c.server = selected.into();
        }
        c
    }

    /// Changes the list of servers: `add=IP|name`, `edit=OLD|IP|name`, `remove=IP`, `select=IP`.
    /// On error nothing changes and the text is for the user.
    pub fn manage(&mut self, action: &str, value: &str) -> Result<(), &'static str> {
        let (ip, rest) = value.split_once('|').unwrap_or((value, ""));
        if action == "add" {
            if self.servers.len() >= MAX_SERVERS {
                return Err("O limite é de 16 servidores");
            }
            let new = self.check(ip, rest, None)?;
            if self.server.is_empty() {
                self.server = new.ip.clone();
            }
            self.servers.push(new);
            return Ok(());
        }
        let at = self.servers.iter().position(|s| s.ip == ip).ok_or("Esse servidor não está mais na lista")?;
        match action {
            "edit" => {
                let (new, name) = rest.split_once('|').unwrap_or((rest, ""));
                let new = self.check(new, name, Some(at))?;
                if self.server == ip {
                    self.server = new.ip.clone();
                }
                self.servers[at] = new;
            }
            "remove" => {
                self.servers.remove(at);
                if self.server == ip {
                    // The one that took its place, or the one before when it was the last.
                    let next = self.servers.get(at).or(self.servers.last());
                    self.server = next.map(|s| s.ip.clone()).unwrap_or_default();
                }
            }
            "select" => self.server = ip.into(),
            _ => return Err("Ação desconhecida"),
        }
        Ok(())
    }

    fn check(&self, ip: &str, name: &str, own: Option<usize>) -> Result<Server, &'static str> {
        let (ip, name) = (ip.trim(), name.trim());
        let blank = |c: char| c.is_whitespace() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}');
        // Includes the Unicode line breaks and the marks that reverse the text around them.
        let control = |c: char| c.is_control() || matches!(c, '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
        if name.chars().all(blank) {
            return Err("Dê um nome ao servidor");
        }
        if name.contains(control) {
            return Err("O nome tem um caractere que não pode ser usado");
        }
        if name.len() > NAME_BYTES || name.graphemes(true).count() > NAME_LIMIT {
            return Err("O nome pode ter até 24 caracteres");
        }
        if !valid_ip(ip) {
            return Err("Use um endereço IP como 192.168.1.50");
        }
        if self.servers.iter().enumerate().any(|(i, s)| s.ip == ip && Some(i) != own) {
            return Err("Esse endereço já está na lista");
        }
        Ok(Server { ip: ip.into(), name: name.into() })
    }

    pub fn set(&mut self, key: &str, value: &str) {
        let on = value == "1";
        match key {
            "source" => self.source = value.into(),
            "send" => self.send = on,
            "only" => self.only = on,
            "delay" => self.delay = value.parse().unwrap_or(0),
            "tray" => self.tray = on,
            "background" => self.background = on,
            _ => {}
        }
    }

    /// `server=` stays alone in its line, so older versions still understand the file.
    fn text(&self) -> String {
        let b = |v: bool| if v { "1" } else { "0" };
        let mut text = format!(
            "server={}\nsource={}\nsend={}\nonly={}\ndelay={}\ntray={}\nbackground={}\n",
            self.server, self.source, b(self.send), b(self.only), self.delay, b(self.tray), b(self.background)
        );
        for s in &self.servers {
            text += &format!("saved={}|{}\n", s.ip, s.name);
        }
        text
    }

    pub fn save(&self) {
        let dir = dir("APPDATA");
        let _ = std::fs::create_dir_all(&dir);
        let _ = replace(&dir.join("config.txt"), &self.text());
    }
}

/// Writes aside and renames, so a power cut leaves the old file or the new one, never half of it.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&temp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(temp, path)
}

fn valid_ip(text: &str) -> bool {
    text.parse::<std::net::Ipv4Addr>().is_ok()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn list(c: &Config) -> Vec<(&str, &str)> {
        c.servers.iter().map(|s| (s.ip.as_str(), s.name.as_str())).collect()
    }

    #[test]
    fn saves_and_loads() {
        let folder = std::env::temp_dir().join(format!("eco-test-{}", std::process::id()));
        std::env::set_var("APPDATA", &folder); // away from the real settings
        let mut c = Config::load();
        assert!(c.server.is_empty() && c.servers.is_empty());
        c.manage("add", "192.168.1.50|Sala = açaí | 👩🏽‍❤️‍💋‍👨🏽 \"x\"").unwrap();
        c.set("send", "1");
        c.save();
        c.manage("add", "192.168.1.19|Quarto").unwrap();
        c.save(); // replaces the existing file
        assert!(Config::load() == c);
        assert_eq!(list(&c)[0].1, "Sala = açaí | 👩🏽‍❤️‍💋‍👨🏽 \"x\"");
        assert_eq!(std::fs::read_dir(folder.join("Eco")).unwrap().count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn migrates_the_single_address() {
        let c = Config::parse("server=192.168.1.50\nsend=1\nonly=1\n");
        assert_eq!((c.server.as_str(), list(&c)), ("192.168.1.50", vec![("192.168.1.50", "Caixa")]));
        assert!(Config::parse(&c.text()) == c);
        // An old version changed the address and the list came from elsewhere.
        let c = Config::parse("server=10.0.0.9\nsaved=10.0.0.1|Sala\n");
        assert_eq!((c.server.as_str(), list(&c)), ("10.0.0.9", vec![("10.0.0.9", "Caixa"), ("10.0.0.1", "Sala")]));
        assert!(Config::parse("server=\n").servers.is_empty());
    }

    #[test]
    fn skips_damaged_lines() {
        let c = Config::parse("saved=10.0.0.1|Sala\nserver=10.0.0.1\nsaved=10.0.0.1|Outra\nsaved=x|y\nsaved=10.0.0.2|\nsaved=10.0.0.3\nsaved=\nlixo\nserver=300.1.1.1\n");
        assert_eq!((c.server.as_str(), list(&c)), ("10.0.0.1", vec![("10.0.0.1", "Sala")]));
        // Without a usable selection, the first of the list.
        assert_eq!(Config::parse("server=\nsaved=10.0.0.1|A\nsaved=10.0.0.2|B\n").server, "10.0.0.1");
    }

    #[test]
    fn refuses_invalid_changes_without_touching_anything() {
        let mut c = Config::parse("server=10.0.0.1\nsaved=10.0.0.1|A\nsaved=10.0.0.2|B\n");
        let before = c.clone();
        let long = "é".repeat(25);
        let zalgo = format!("a{}", "\u{301}".repeat(500));
        for name in ["", "  ", "\u{200B}", "a\nb", "a\rb", "a\u{85}b", "a\u{2028}b", "a\u{202E}b", "a\0b", &long, &zalgo] {
            assert!(c.manage("add", &format!("10.0.0.3|{name}")).is_err(), "{name:?}");
            assert!(c.manage("edit", &format!("10.0.0.1|10.0.0.1|{name}")).is_err(), "{name:?}");
        }
        for ip in ["", "10.0.0", "10.0.0.256", "10.0.0.01", "::1", "eco.local", "10.0.0.3:80", "10.0.0.2"] {
            assert!(c.manage("add", &format!("{ip}|C")).is_err(), "{ip}");
            assert!(c.manage("edit", &format!("10.0.0.1|{ip}|C")).is_err(), "{ip}");
        }
        for (action, value) in [("edit", "10.0.0.9|10.0.0.8|C"), ("remove", "10.0.0.9"), ("select", "10.0.0.9"), ("select", ""), ("x", "10.0.0.1")] {
            assert!(c.manage(action, value).is_err(), "{action} {value}");
        }
        assert!(c == before);
    }

    #[test]
    fn counts_characters_as_people_do() {
        let mut c = Config::parse("");
        for (i, name) in ["é".repeat(24), "e\u{301}".repeat(24), "👩🏽‍❤️‍💋‍👨🏽".repeat(24), "  Sala  ".into()].iter().enumerate() {
            c.manage("add", &format!(" 10.0.0.{i} |{name}")).unwrap();
        }
        assert_eq!(list(&c)[3], ("10.0.0.3", "Sala"));
        assert!(Config::parse(&c.text()) == c);
    }

    #[test]
    fn stops_at_the_limit() {
        let mut c = Config::parse("");
        for i in 0..MAX_SERVERS {
            c.manage("add", &format!("10.0.0.{i}|{i}")).unwrap();
        }
        assert!(c.manage("add", "10.0.1.1|x").is_err());
        assert_eq!((c.server.as_str(), c.servers.len()), ("10.0.0.0", MAX_SERVERS));
    }

    #[test]
    fn edits_and_removes_the_selected() {
        let mut c = Config::parse("server=10.0.0.2\nsaved=10.0.0.1|A\nsaved=10.0.0.2|B\nsaved=10.0.0.3|C\n");
        c.manage("edit", "10.0.0.2|10.0.0.2|Bê").unwrap(); // its own address is not a repetition
        assert_eq!(c.server, "10.0.0.2");
        c.manage("edit", "10.0.0.2|10.0.0.7|Bê").unwrap();
        assert_eq!((c.server.as_str(), list(&c)[1]), ("10.0.0.7", ("10.0.0.7", "Bê")));
        c.manage("edit", "10.0.0.1|10.0.0.4|A").unwrap();
        assert_eq!(c.server, "10.0.0.7");
        c.manage("remove", "10.0.0.7").unwrap();
        assert_eq!(c.server, "10.0.0.3");
        c.manage("remove", "10.0.0.3").unwrap();
        assert_eq!(c.server, "10.0.0.4");
        c.manage("add", "10.0.0.5|D").unwrap();
        c.manage("remove", "10.0.0.5").unwrap(); // not the selected one
        assert_eq!(c.server, "10.0.0.4");
        c.manage("remove", "10.0.0.4").unwrap();
        assert!(c.server.is_empty() && c.servers.is_empty());
        assert!(Config::parse(&c.text()) == c);
    }
}
