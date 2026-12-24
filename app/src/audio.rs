//! Captures what a playback device is playing (WASAPI loopback) and sends it to the Eco server.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const PAYLOAD: usize = 576; // 3 ms at 48 kHz

pub struct Sender {
    pub device: String,
    pub failed: Arc<AtomicBool>,
    _stream: cpal::Stream,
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
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| text(&e))?;
    socket.connect((server, 4010)).map_err(|e| text(&e))?;
    let failed = Arc::new(AtomicBool::new(false));
    let format = config.sample_format();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &config.into(), socket, failed.clone(), delay),
        SampleFormat::I16 => build::<i16>(&device, &config.into(), socket, failed.clone(), delay),
        SampleFormat::I32 => build::<i32>(&device, &config.into(), socket, failed.clone(), delay),
        other => return Err(format!("formato {other} não suportado")),
    }?;
    stream.play().map_err(|e| text(&e))?;
    Ok(Sender { device: name.into(), failed, _stream: stream })
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    socket: UdpSocket,
    failed: Arc<AtomicBool>,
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
                        let _ = socket.send(&packet);
                        packet.truncate(5);
                    }
                }
                // Send what is left now instead of holding it until the next capture.
                if packet.len() > 5 {
                    let _ = socket.send(&packet);
                    packet.truncate(5);
                }
            },
            move |_| failed.store(true, Ordering::SeqCst),
            None,
        )
        .map_err(|e| e.to_string())
}
