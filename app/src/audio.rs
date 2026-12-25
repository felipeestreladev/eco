//! Captures what a playback device is playing (WASAPI loopback) and sends it to the Eco server.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::io::ErrorKind;
use std::net::{IpAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PAYLOAD: usize = 576; // 3 ms at 48 kHz
/// A new socket that also cannot send is not replaced before this.
const RETRY: Duration = Duration::from_secs(15);

pub struct Sender {
    pub device: String,
    pub failed: Arc<AtomicBool>,
    /// The last packet could not leave this PC.
    pub blocked: Arc<AtomicBool>,
    local: IpAddr,
    started: Instant,
    _stream: cpal::Stream,
}

impl Sender {
    pub fn stale(&self, route: Option<IpAddr>) -> bool {
        stale(self.local, route, self.blocked.load(Ordering::Relaxed), self.started.elapsed())
    }
}

/// A connected socket keeps the address and route of the moment it was made, even after the network changes.
fn stale(local: IpAddr, route: Option<IpAddr>, blocked: bool, age: Duration) -> bool {
    route != Some(local) || (blocked && age > RETRY)
}

fn connect(server: &str) -> std::io::Result<UdpSocket> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect((server, 4010))?;
    Ok(socket)
}

/// The address this PC would use now to reach the server; None without a route. Sends nothing.
pub fn route(server: &str) -> Option<IpAddr> {
    Some(connect(server).ok()?.local_addr().ok()?.ip())
}

/// An answer such as "port closed" (server off) means the packet did leave.
fn sent(result: std::io::Result<usize>) -> bool {
    result.map_or_else(|e| e.kind() == ErrorKind::ConnectionReset, |_| true)
}

pub fn outputs() -> Vec<String> {
    let Ok(devices) = cpal::default_host().output_devices() else { return Vec::new() };
    devices.filter_map(|d| d.name().ok()).collect()
}

pub fn default_output() -> Option<String> {
    cpal::default_host().default_output_device()?.name().ok()
}

/// The chosen device; automatic means the virtual cable if present, else the PC's output.
pub fn resolve(source: &str) -> Option<String> {
    let all = outputs();
    if source.is_empty() {
        all.into_iter().find(|n| n.starts_with("CABLE Input")).or_else(default_output)
    } else {
        all.into_iter().find(|n| n == source)
    }
}

pub fn start(name: &str, server: &str, delay: u8) -> Result<Sender, String> {
    let text = |e: &dyn std::fmt::Display| e.to_string();
    let device = cpal::default_host()
        .output_devices()
        .map_err(|e| text(&e))?
        .find(|d| d.name().is_ok_and(|n| n == name))
        .ok_or("dispositivo não encontrado")?;
    let config = device.default_output_config().map_err(|e| text(&e))?;
    let socket = connect(server).map_err(|e| text(&e))?;
    let local = socket.local_addr().map_err(|e| text(&e))?.ip();
    let failed = Arc::new(AtomicBool::new(false));
    let blocked = Arc::new(AtomicBool::new(false));
    let format = config.sample_format();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &config.into(), socket, failed.clone(), blocked.clone(), delay),
        SampleFormat::I16 => build::<i16>(&device, &config.into(), socket, failed.clone(), blocked.clone(), delay),
        SampleFormat::I32 => build::<i32>(&device, &config.into(), socket, failed.clone(), blocked.clone(), delay),
        other => return Err(format!("formato {other} não suportado")),
    }?;
    stream.play().map_err(|e| text(&e))?;
    Ok(Sender { device: name.into(), failed, blocked, local, started: Instant::now(), _stream: stream })
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    socket: UdpSocket,
    failed: Arc<AtomicBool>,
    blocked: Arc<AtomicBool>,
    delay: u8,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    i16: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    // Scream header: rate as a multiple of 44.1 or 48 kHz, 16 bit, stereo.
    let rate_byte = if rate % 44_100 == 0 {
        128 + (rate / 44_100) as u8
    } else {
        (rate / 48_000).max(1) as u8
    };
    let mut packet = Vec::with_capacity(5 + PAYLOAD);
    packet.extend_from_slice(&[rate_byte, 16, 2, 3, delay]);
    let mut silent_frames = 0u32;
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                for frame in data.chunks_exact(channels) {
                    let left: i16 = frame[0].to_sample();
                    let right: i16 = frame[(channels > 1) as usize].to_sample();
                    // After a second of silence stop sending, so the server frees the speaker.
                    silent_frames = if left == 0 && right == 0 { silent_frames.saturating_add(1) } else { 0 };
                    if silent_frames > rate {
                        packet.truncate(5);
                        continue;
                    }
                    packet.extend_from_slice(&left.to_le_bytes());
                    packet.extend_from_slice(&right.to_le_bytes());
                    if packet.len() == 5 + PAYLOAD {
                        blocked.store(!sent(socket.send(&packet)), Ordering::Relaxed);
                        packet.truncate(5);
                    }
                }
                // Send what is left now instead of holding it until the next capture.
                if packet.len() > 5 {
                    blocked.store(!sent(socket.send(&packet)), Ordering::Relaxed);
                    packet.truncate(5);
                }
            },
            move |_| failed.store(true, Ordering::SeqCst),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restarts_only_when_the_network_changed() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let (home, vpn) = (ip("192.168.1.30"), ip("100.64.0.7"));
        let (new, old) = (Duration::from_secs(3), RETRY + Duration::from_secs(1));
        assert!(!stale(home, Some(home), false, old));
        assert!(stale(vpn, Some(home), false, new));
        assert!(stale(home, None, false, new));
        assert!(!stale(home, Some(home), true, new));
        assert!(stale(home, Some(home), true, old));
    }

    #[test]
    fn finds_the_route() {
        assert_eq!(route("127.0.0.1"), Some("127.0.0.1".parse().unwrap()));
        assert_eq!(route("0.0.0.0"), None);
    }

    #[test]
    fn a_server_that_is_off_is_not_a_network_error() {
        assert!(sent(Ok(5)));
        assert!(sent(Err(ErrorKind::ConnectionReset.into())));
        assert!(!sent(Err(ErrorKind::NetworkUnreachable.into())));
    }
}
