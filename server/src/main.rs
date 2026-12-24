//! Eco server: plays on this machine the sound a PC sends over the local network.
//! The packet is the Scream one (5-byte header plus PCM).
mod web;

use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, ValueOr};
use std::net::{IpAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HEADER: usize = 5;

/// What the control page shows.
#[derive(Default)]
pub struct Status {
    pub last: Option<Instant>,
    pub source: Option<IpAddr>,
    pub format: String,
    pub delay: u32,
    /// Loudest sample since the page last asked, 0 to 100.
    pub level: u32,
}

pub fn is_local(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_loopback())
}

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

/// Automatic mode limits, in milliseconds of audio held before playing.
const AUTO_MIN: u32 = 15;
const AUTO_MAX: u32 = 140;

fn open(device: &str, h: &[u8]) -> Result<(PCM, u32), alsa::Error> {
    let base = if h[0] >= 128 { 44_100 } else { 48_000 };
    let rate: u32 = base * u32::from(h[0] % 128).max(1);
    let format = match h[1] {
        24 => Format::S243LE,
        32 => Format::S32LE,
        _ => Format::S16LE,
    };
    let pcm = PCM::new(device, Direction::Playback, false)?;
    {
        let hw = HwParams::any(&pcm)?;
        hw.set_access(Access::RWInterleaved)?;
        hw.set_format(format)?;
        hw.set_channels(u32::from(h[2]))?;
        hw.set_rate(rate, ValueOr::Nearest)?;
        // Many cards allow only 32 periods, so short periods would cap the whole buffer.
        hw.set_period_size_near(i64::from(rate / 100), ValueOr::Nearest)?; // 10 ms
        hw.set_buffer_size_near(i64::from(rate / 2))?; // room for any target
        pcm.hw_params(&hw)?;
    }
    eprintln!("playing {rate} Hz, {} bit, {} ch", h[1], h[2]);
    Ok((pcm, rate))
}

/// Audio that has to pile up before playback (re)starts.
fn set_target(pcm: &PCM, rate: u32, ms: u32) -> Result<(), alsa::Error> {
    let sw = pcm.sw_params_current()?;
    // A threshold above the buffer would never be reached and nothing would play.
    let room = pcm.hw_params_current()?.get_buffer_size()? - i64::from(rate / 50);
    sw.set_start_threshold(i64::from(rate * ms / 1000).min(room))?;
    pcm.sw_params(&sw)
}

fn main() -> std::io::Result<()> {
    let device = env("DEVICE", "plughw:0,0");
    let socket = UdpSocket::bind(env("LISTEN", "0.0.0.0:4010"))?;
    // Closing the device when idle lets other programs use the speaker.
    socket.set_read_timeout(Some(Duration::from_secs(2)))?;

    let status = Arc::new(Mutex::new(Status::default()));
    web::serve(
        env("HTTP", "0.0.0.0:8090"),
        status.clone(),
        env("MIXER", "hw:0"),
        socket.local_addr()?.port(),
    );

    let mut buf = [0u8; 2048];
    let mut out: Option<(PCM, u32)> = None;
    let mut current = [0u8; HEADER];
    // Byte 4 of the header is the delay asked by the sender in ms; 0 means automatic.
    let mut auto_ms = AUTO_MIN;
    let mut stable_since = Instant::now();
    let (mut window, mut lowest, mut trim) = (Instant::now(), i64::MAX, 0i64);
    loop {
        let (len, from) = match socket.recv_from(&mut buf) {
            Ok(packet) => packet,
            Err(_) => {
                out = None;
                continue;
            }
        };
        if !is_local(from.ip()) || len <= HEADER || buf[2] == 0 {
            continue;
        }
        let wanted = u32::from(buf[4]);
        let target = if wanted == 0 { auto_ms } else { wanted };
        if out.is_none() || current != buf[..HEADER] {
            out = None;
            current.copy_from_slice(&buf[..HEADER]);
            let opened = open(&device, &current).and_then(|(pcm, rate)| {
                set_target(&pcm, rate, target)?;
                Ok((pcm, rate))
            });
            match opened {
                Ok(opened) => out = Some(opened),
                Err(e) => {
                    eprintln!("cannot open {device}: {e}");
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            }
            stable_since = Instant::now();
            (window, lowest, trim) = (Instant::now(), i64::MAX, 0);
        }
        {
            let base = if buf[0] >= 128 { 44_100 } else { 48_000 };
            let rate = base * u32::from(buf[0] % 128).max(1);
            let mut s = status.lock().unwrap_or_else(|e| e.into_inner());
            s.last = Some(Instant::now());
            s.source = Some(from.ip());
            s.delay = target;
            if buf[1] == 16 {
                let peak = buf[HEADER..len].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max();
                s.level = s.level.max((u32::from(peak.unwrap_or(0)) * 100).div_ceil(32768));
            }
            s.format = format!("{} kHz · {} bits", f64::from(rate) / 1000.0, buf[1]);
        }
        let Some((pcm, rate)) = out.as_ref() else { continue };
        if wanted == 0 && auto_ms > AUTO_MIN && stable_since.elapsed() > Duration::from_secs(20) {
            auto_ms -= 5;
            stable_since = Instant::now();
            let _ = set_target(pcm, *rate, auto_ms);
        }
        // A burst after a Wi-Fi stall is kept, it covers the next stall. Delay that never drains
        // for a whole window is pure latency: trim it. The hard cap bounds the worst case.
        let ms = |t: u32| i64::from(rate * t / 1000);
        let queued = pcm.delay().unwrap_or(0);
        lowest = lowest.min(queued);
        if window.elapsed() > Duration::from_secs(5) {
            trim = (lowest - ms(target + 10)).max(0);
            lowest = i64::MAX;
            window = Instant::now();
        }
        let frames = (len - HEADER) as i64 / i64::from(buf[2]) / i64::from(buf[1].max(8) / 8);
        if trim > 0 || queued > ms(target * 2 + 40) {
            trim -= frames;
            continue;
        }
        let audio = &buf[HEADER..len];
        // A failed write (underrun) is retried once; if the device is gone, reopen on the next packet.
        let error = pcm.io_bytes().writei(audio).err();
        let lost = match error {
            Some(e) if pcm.try_recover(e, true).is_ok() => {
                eprintln!("underrun");
                if wanted == 0 {
                    auto_ms = (auto_ms + 10).min(AUTO_MAX);
                    stable_since = Instant::now();
                    let _ = set_target(pcm, *rate, auto_ms);
                }
                let _ = pcm.io_bytes().writei(audio);
                false
            }
            Some(_) => true,
            None => false,
        };
        if lost {
            out = None;
        }
    }
}
