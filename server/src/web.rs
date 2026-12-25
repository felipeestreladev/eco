//! Tiny control page: status, volume, mute and test sound. LAN only.
use crate::{is_local, Status};
use alsa::mixer::{Mixer, SelemChannelId, SelemId};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("index.html");
static TESTING: AtomicBool = AtomicBool::new(false);

/// Reads Master (volume %, sound on), applying the requested changes first.
fn mixer(card: &str, volume: Option<i64>, on: Option<bool>) -> Result<(i64, bool), alsa::Error> {
    let mixer = Mixer::new(card, false)?;
    let Some(master) = mixer.find_selem(&SelemId::new("Master", 0)) else {
        return Ok((0, true)); // no control to read: do not claim it is muted
    };
    let (min, max) = master.get_playback_volume_range();
    let span = (max - min).max(1);
    if let Some(percent) = volume {
        master.set_playback_volume_all(min + (percent.clamp(0, 100) * span + 50) / 100)?;
    }
    if let Some(on) = on {
        master.set_playback_switch_all(i32::from(on))?;
    }
    let raw = master.get_playback_volume(SelemChannelId::mono())?;
    let on = master.get_playback_switch(SelemChannelId::mono())? != 0;
    Ok((((raw - min) * 100 + span / 2) / span, on))
}

/// Plays a note on the left, then on the right, through the same path the PC uses.
fn test_sound(port: u16) {
    if TESTING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        if let Ok(socket) = UdpSocket::bind("127.0.0.1:0") {
            let start = Instant::now();
            let mut packet = [0u8; 5 + 1152];
            packet[..5].copy_from_slice(&[1, 16, 2, 3, 0]); // 48 kHz, 16 bit, stereo
            for n in 0..300u32 {
                let (channel, freq) = if n < 150 { (0, 523.25) } else { (1, 659.25) };
                for f in 0..288u32 {
                    let t = ((n % 150) * 288 + f) as f32 / 48_000.0;
                    let fade = (t * 30.0).min((0.9 - t) * 30.0).clamp(0.0, 1.0);
                    let v = ((t * freq * std::f32::consts::TAU).sin() * fade * 9000.0) as i16;
                    let at = 5 + (f as usize) * 4;
                    packet[at..at + 4].fill(0);
                    packet[at + channel * 2..at + channel * 2 + 2].copy_from_slice(&v.to_le_bytes());
                }
                let _ = socket.send_to(&packet, ("127.0.0.1", port));
                let due = Duration::from_millis(u64::from(n + 1) * 6);
                std::thread::sleep(due.saturating_sub(start.elapsed()));
            }
        }
        TESTING.store(false, Ordering::SeqCst);
    });
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn handle(mut stream: TcpStream, status: &Mutex<Status>, card: &str, port: u16) -> std::io::Result<()> {
    if !is_local(stream.peer_addr()?.ip()) {
        return Ok(());
    }
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    stream.set_write_timeout(Some(Duration::from_secs(1)))?;
    let mut buf = [0u8; 4096];
    let len = stream.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..len]);
    let mut words = request.split_whitespace();
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    // Browsers only let this page send the custom header, so other sites cannot drive the speaker.
    let trusted = request.to_ascii_lowercase().contains("\r\nx-caixa:");

    match (method, path) {
        ("GET", "/") => return respond(&mut stream, "200 OK", "text/html", PAGE),
        ("GET", "/api/status") => {}
        ("POST", "/api/volume") if trusted => {
            let value = query.strip_prefix("v=").and_then(|v| v.parse().ok());
            let _ = mixer(card, value, None);
        }
        ("POST", "/api/sound") if trusted => {
            let _ = mixer(card, None, Some(query == "on=1"));
        }
        ("POST", "/api/test") if trusted => test_sound(port),
        _ => return respond(&mut stream, "404 Not Found", "text/plain", "not found"),
    }
    let (volume, on) = mixer(card, None, None).unwrap_or((0, true));
    let (playing, source, format, delay, level) = {
        let mut s = status.lock().unwrap_or_else(|e| e.into_inner());
        let playing = s.last.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        (playing, s.source.map(|ip| ip.to_string()).unwrap_or_default(), s.format.clone(), s.delay, std::mem::take(&mut s.level))
    };
    let body = format!(
        r#"{{"playing":{playing},"source":"{source}","format":"{format}","delay":{delay},"level":{level},"volume":{volume},"on":{on}}}"#
    );
    respond(&mut stream, "200 OK", "application/json", &body)
}

pub fn serve(listen: String, status: Arc<Mutex<Status>>, card: String, port: u16) {
    std::thread::spawn(move || match TcpListener::bind(&listen) {
        Ok(listener) => {
            for stream in listener.incoming().flatten() {
                let _ = handle(stream, &status, &card, port);
            }
        }
        Err(e) => eprintln!("cannot listen on {listen}: {e}"),
    });
}
