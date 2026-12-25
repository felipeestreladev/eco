//! Settings window: the server's page plus the options of this computer, on 127.0.0.1 only.
use crate::{config, Shared};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const PAGE: &str = include_str!("../../server/src/index.html");

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn json(text: &str) -> String {
    let escaped: String = text
        .chars()
        .filter(|c| !c.is_control())
        .flat_map(|c| (c == '"' || c == '\\').then_some('\\').into_iter().chain([c]))
        .collect();
    format!("\"{escaped}\"")
}

/// Forwards volume, test and status to the server.
fn proxy(server: &str, method: &str, target: &str) -> Option<Vec<u8>> {
    let address: SocketAddr = format!("{server}:8090").parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(1200)).ok()?;
    stream.set_read_timeout(Some(Duration::from_millis(1500))).ok()?;
    // One write: the server reads the request in a single call.
    let request = format!("{method} {target} HTTP/1.1\r\nHost: {server}\r\nX-Caixa: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).ok()?;
    Some(answer)
}

fn state(shared: &Shared) -> String {
    let c = shared.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let note = shared.note.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let names = shared.devices.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let cable = names.iter().any(|n| n.starts_with("CABLE Input"));
    let devices: Vec<String> = names.iter().map(|n| json(n)).collect();
    let servers: Vec<String> =
        c.servers.iter().map(|s| format!(r#"{{"ip":{},"name":{}}}"#, json(&s.ip), json(&s.name))).collect();
    format!(
        r#"{{"server":{},"servers":[{}],"source":{},"send":{},"only":{},"delay":{},"tray":{},"background":{},"autostart":{},"note":{},"cable":{},"devices":[{}]}}"#,
        json(&c.server),
        servers.join(","),
        json(&c.source),
        c.send,
        c.only,
        c.delay,
        c.tray,
        c.background,
        shared.autostart.load(Ordering::SeqCst),
        json(&note),
        cable,
        devices.join(",")
    )
}

fn handle(mut stream: TcpStream, shared: &Shared, host: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut buf = [0u8; 4096];
    let len = stream.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..len]);
    let lower = request.to_ascii_lowercase();
    let mut words = request.split_whitespace();
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    // Refuses other host names (DNS rebinding) and writes that did not come from this page.
    if !lower.contains(&format!("\r\nhost: {host}\r\n")) || (method == "POST" && !lower.contains("\r\nx-caixa:")) {
        return respond(&mut stream, "403 Forbidden", "text/plain", "forbidden");
    }
    match (method, path) {
        ("GET", "/") => respond(&mut stream, "200 OK", "text/html", PAGE),
        ("GET", "/api/app") => respond(&mut stream, "200 OK", "application/json", &state(shared)),
        ("POST", "/api/app") => {
            let (key, value) = query.split_once('=').unwrap_or((query, ""));
            let value = decode(value);
            match key {
                "autostart" => {
                    config::set_autostart(value == "1");
                    shared.autostart.store(config::autostart(), Ordering::SeqCst);
                }
                "add" | "edit" | "remove" | "select" => {
                    let done = shared.config.lock().unwrap_or_else(|e| e.into_inner()).manage(key, &value);
                    if let Err(text) = done {
                        let body = format!(r#"{{"error":{}}}"#, json(text));
                        return respond(&mut stream, "400 Bad Request", "application/json", &body);
                    }
                    shared.save();
                }
                "open" => shared.open.store(true, Ordering::SeqCst),
                "quit" => shared.quit.store(true, Ordering::SeqCst),
                _ => {
                    shared.config.lock().unwrap_or_else(|e| e.into_inner()).set(key, &value);
                    shared.save();
                }
            }
            respond(&mut stream, "200 OK", "application/json", &state(shared))
        }
        (_, p) if p.starts_with("/api/") => {
            let server = shared.config.lock().unwrap_or_else(|e| e.into_inner()).server.clone();
            // The page says which server it means, so a volume change cannot land on another one after a switch.
            if lower.contains("\r\nx-server:") && !lower.contains(&format!("\r\nx-server: {server}\r\n")) {
                return respond(&mut stream, "409 Conflict", "text/plain", "other server");
            }
            match proxy(&server, method, target) {
                Some(answer) => stream.write_all(&answer),
                None => respond(&mut stream, "502 Bad Gateway", "text/plain", "offline"),
            }
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", "not found"),
    }
}

pub fn serve(listener: TcpListener, shared: Arc<Shared>, host: String) {
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (shared, host) = (shared.clone(), host.clone());
            std::thread::spawn(move || handle(stream, &shared, &host));
        }
    });
}
