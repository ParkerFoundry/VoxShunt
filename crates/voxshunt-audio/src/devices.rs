use crate::com::ComGuard;
use crate::error::{AudioError, AudioResult};
use crate::types::AudioDevice;

#[cfg(windows)]
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    eConsole, eRender, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
#[cfg(windows)]
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
#[cfg(windows)]
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

const VIRTUAL_KEYWORDS: &[&str] = &[
    "vb-audio",
    "cable input",
    "virtual audio",
    "steam streaming",
    "voicemeeter",
    "virtual cable",
    "steelseries sonar",
    "blackhole",
    "vac",
    "null",
];

pub fn is_virtual_sink_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    VIRTUAL_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

#[cfg(windows)]
pub(crate) fn create_enumerator() -> AudioResult<IMMDeviceEnumerator> {
    unsafe { Ok(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?) }
}

#[cfg(windows)]
pub(crate) fn device_id_string(device: &IMMDevice) -> AudioResult<String> {
    unsafe {
        let pwstr = device.GetId()?;
        let s = pwstr
            .to_string()
            .map_err(|e| AudioError::Windows(e.to_string()))?;
        CoTaskMemFree(Some(pwstr.0 as _));
        Ok(s)
    }
}

#[cfg(windows)]
pub(crate) fn device_friendly_name(device: &IMMDevice) -> AudioResult<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        let prop = store.GetValue(&PKEY_Device_FriendlyName)?;
        let pwstr = PropVariantToStringAlloc(&prop)?;
        let name = pwstr
            .to_string()
            .map_err(|e| AudioError::Windows(e.to_string()))?;
        CoTaskMemFree(Some(pwstr.0 as _));
        Ok(name)
    }
}

/// Enumerate all active Windows playback (render) endpoints.
#[cfg(windows)]
pub fn list_playback_devices() -> AudioResult<Vec<AudioDevice>> {
    let _com = ComGuard::init_mta();
    let enumerator = create_enumerator()?;

    let default_id = unsafe {
        enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .ok()
            .and_then(|d| device_id_string(&d).ok())
    };

    let collection = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)? };
    let count = unsafe { collection.GetCount()? };

    let mut devices = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let dev = unsafe { collection.Item(idx)? };
        let id = device_id_string(&dev)?;
        let name = device_friendly_name(&dev).unwrap_or_else(|_| id.clone());
        let is_default = default_id.as_deref() == Some(id.as_str());
        let is_virtual_candidate = is_virtual_sink_name(&name);
        devices.push(AudioDevice {
            id,
            name,
            is_default,
            is_virtual_candidate,
        });
    }

    // Sort: physical default first, then other physical devices, then virtual candidates.
    devices.sort_by(|a, b| {
        a.is_virtual_candidate
            .cmp(&b.is_virtual_candidate)
            .then_with(|| b.is_default.cmp(&a.is_default))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(devices)
}

#[cfg(not(windows))]
pub fn list_playback_devices() -> AudioResult<Vec<AudioDevice>> {
    Ok(Vec::new())
}

/// Returns the current default Windows playback endpoint ID (console role).
#[cfg(windows)]
pub fn get_default_playback_device_id() -> AudioResult<Option<String>> {
    let _com = ComGuard::init_mta();
    let enumerator = create_enumerator()?;
    let default = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok() };
    Ok(default.and_then(|d| device_id_string(&d).ok()))
}

#[cfg(not(windows))]
pub fn get_default_playback_device_id() -> AudioResult<Option<String>> {
    Ok(None)
}

/// Resolve an `IMMDevice` by endpoint ID, or fall back to default render endpoint if `None`.
#[cfg(windows)]
pub(crate) fn open_playback_device(device_id: Option<&str>) -> AudioResult<(IMMDevice, String)> {
    let enumerator = create_enumerator()?;
    if let Some(id) = device_id {
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        let dev = unsafe {
            enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .map_err(|_| AudioError::DeviceNotFound(id.to_string()))?
        };
        Ok((dev, id.to_string()))
    } else {
        let dev = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole)? };
        let id = device_id_string(&dev)?;
        Ok((dev, id))
    }
}
