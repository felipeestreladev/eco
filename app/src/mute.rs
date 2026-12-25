//! Silences the PC's own speakers while the sound goes to the server. No driver needed:
//! loopback capture keeps receiving audio from a muted device.
use crate::config;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_APARTMENTTHREADED, STGM_READ};

fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

fn volume(device: &IMMDevice) -> windows::core::Result<IAudioEndpointVolume> {
    unsafe { device.Activate(CLSCTX_ALL, None) }
}

/// The level meter of the playback device with this name.
pub fn meter(name: &str) -> Option<IAudioMeterInformation> {
    unsafe {
        let devices = enumerator().ok()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
        (0..devices.GetCount().ok()?).find_map(|i| {
            let device = devices.Item(i).ok()?;
            let found = device.OpenPropertyStore(STGM_READ).ok()?.GetValue(&PKEY_Device_FriendlyName).ok()?;
            (found.to_string() == name).then(|| device.Activate(CLSCTX_ALL, None).ok()).flatten()
        })
    }
}

/// Remembers which device we muted, so a crash or power cut does not leave the PC silent.
fn marker() -> std::path::PathBuf {
    config::dir("APPDATA").join("muted.txt")
}

/// Mutes the default output. Does nothing if the user had already muted it.
pub fn mute() {
    let result = (|| -> windows::core::Result<()> {
        unsafe {
            let device = enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let volume = volume(&device)?;
            if volume.GetMute()?.as_bool() {
                return Ok(());
            }
            let id: PWSTR = device.GetId()?;
            let text = id.to_string().unwrap_or_default();
            CoTaskMemFree(Some(id.0 as _));
            let _ = std::fs::create_dir_all(config::dir("APPDATA"));
            let _ = std::fs::write(marker(), text);
            volume.SetMute(true, std::ptr::null())
        }
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(marker());
    }
}

/// Undoes `mute`, on the same device even if the default output changed meanwhile.
pub fn restore() {
    let Ok(id) = std::fs::read_to_string(marker()) else { return };
    let done = (|| -> windows::core::Result<()> {
        unsafe {
            let device = enumerator()?.GetDevice(&HSTRING::from(id.trim()))?;
            volume(&device)?.SetMute(false, std::ptr::null())
        }
    })();
    if done.is_ok() {
        let _ = std::fs::remove_file(marker());
    }
}
