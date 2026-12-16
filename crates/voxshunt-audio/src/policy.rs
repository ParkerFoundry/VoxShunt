//! Safe Rust wrapper around Windows' internal `Windows.Media.Internal.AudioPolicyConfig`
//! WinRT/COM interface (`IAudioPolicyConfigFactory`), used by Windows Sound Settings,
//! EarTrumpet, and SoundSwitch to route individual applications to specific audio endpoints.

use crate::com::ComGuard;
use crate::error::{AudioError, AudioResult};

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use windows::core::{IInspectable, Interface, GUID, HRESULT, HSTRING};
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, EDataFlow, ERole,
};
#[cfg(windows)]
use windows::Win32::System::WinRT::RoGetActivationFactory;

/// Device interface class GUID for audio render endpoints (`DEVINTERFACE_AUDIO_RENDER`).
const DEVINTERFACE_AUDIO_RENDER: &str = "{e6327cad-dcec-4949-ae8a-991e976a79d2}";

/// Windows 10 Build 21390+ / Windows 11 IID for `IAudioPolicyConfigFactory`.
#[cfg(windows)]
const IID_AUDIO_POLICY_CONFIG_21H2: GUID = GUID::from_u128(0xab3d4648_e242_459f_b02f_541c70306324);

/// Downlevel Windows 10 (1803–21H1) IID for `IAudioPolicyConfigFactory`.
#[cfg(windows)]
const IID_AUDIO_POLICY_CONFIG_DOWNLEVEL: GUID =
    GUID::from_u128(0x2a59116d_6c4f_45e0_a74f_707e3fef9258);

/// Format a standard MMDevice endpoint ID (`{0.0.0.00000000}.{guid}`) into the
/// device-interface path expected by `SetPersistedDefaultAudioEndpoint`.
pub fn format_render_device_interface_id(mmdevice_id: &str) -> String {
    if mmdevice_id.starts_with(r"\\?\SWD#MMDEVAPI#") {
        mmdevice_id.to_string()
    } else {
        format!(r"\\?\SWD#MMDEVAPI#{mmdevice_id}#{DEVINTERFACE_AUDIO_RENDER}")
    }
}

/// Extract the bare MMDevice ID from a device-interface path returned by
/// `GetPersistedDefaultAudioEndpoint`.
pub fn extract_mmdevice_id(interface_id: &str) -> Option<String> {
    let trimmed = interface_id.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = trimmed
        .strip_prefix(r"\\?\SWD#MMDEVAPI#")
        .unwrap_or(trimmed);
    let end = stripped.find("#{")?;
    Some(stripped[..end].to_string())
}

#[cfg(windows)]
struct RawPolicyFactory {
    ptr: *mut c_void,
    set_slot: usize,
    get_slot: usize,
    clear_slot: usize,
}

#[cfg(windows)]
impl RawPolicyFactory {
    fn acquire() -> AudioResult<Self> {
        let class_name = HSTRING::from("Windows.Media.Internal.AudioPolicyConfig");
        let factory: IInspectable = unsafe { RoGetActivationFactory(&class_name)? };

        // Try Windows 11 / 21H2+ interface first (slots 25, 26, 27).
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { factory.query(&IID_AUDIO_POLICY_CONFIG_21H2, &mut ptr) };
        if hr.is_ok() && !ptr.is_null() {
            return Ok(Self {
                ptr,
                set_slot: 25,
                get_slot: 26,
                clear_slot: 27,
            });
        }

        // Fallback to Windows 10 (1803–21H1) interface (slots 24, 25, 26).
        let hr2 = unsafe { factory.query(&IID_AUDIO_POLICY_CONFIG_DOWNLEVEL, &mut ptr) };
        if hr2.is_ok() && !ptr.is_null() {
            return Ok(Self {
                ptr,
                set_slot: 24,
                get_slot: 25,
                clear_slot: 26,
            });
        }

        Err(AudioError::Policy(format!(
            "Failed to query IAudioPolicyConfigFactory (21H2=0x{:08X}, downlevel=0x{:08X})",
            hr.0 as u32, hr2.0 as u32
        )))
    }

    #[inline]
    unsafe fn vtable_fn(&self, slot: usize) -> *const c_void {
        let vtable = *(self.ptr as *const *const *const c_void);
        *vtable.add(slot)
    }

    fn set_persisted_endpoint(
        &self,
        pid: u32,
        flow: EDataFlow,
        role: ERole,
        device_interface_id: Option<&str>,
    ) -> AudioResult<()> {
        type SetFn = unsafe extern "system" fn(
            this: *mut c_void,
            process_id: u32,
            flow: EDataFlow,
            role: ERole,
            device_id: *mut c_void,
        ) -> HRESULT;

        let hstr = device_interface_id.map(HSTRING::from);
        let raw_hstr: *mut c_void = match &hstr {
            Some(h) => unsafe { std::mem::transmute_copy(h) },
            None => std::ptr::null_mut(),
        };

        let hr = unsafe {
            let func: SetFn = std::mem::transmute(self.vtable_fn(self.set_slot));
            func(self.ptr, pid, flow, role, raw_hstr)
        };
        drop(hstr);

        if hr.is_ok() {
            Ok(())
        } else {
            Err(AudioError::Policy(format!(
                "SetPersistedDefaultAudioEndpoint(pid={pid}) failed: 0x{:08X}",
                hr.0 as u32
            )))
        }
    }

    fn get_persisted_endpoint(
        &self,
        pid: u32,
        flow: EDataFlow,
        role: ERole,
    ) -> AudioResult<Option<String>> {
        type GetFn = unsafe extern "system" fn(
            this: *mut c_void,
            process_id: u32,
            flow: EDataFlow,
            role: ERole,
            device_id: *mut HSTRING,
        ) -> HRESULT;

        let mut out = HSTRING::new();
        let hr = unsafe {
            let func: GetFn = std::mem::transmute(self.vtable_fn(self.get_slot));
            func(self.ptr, pid, flow, role, &mut out)
        };

        if hr.is_ok() {
            let s = out.to_string();
            if s.is_empty() {
                Ok(None)
            } else {
                Ok(Some(s))
            }
        } else {
            Err(AudioError::Policy(format!(
                "GetPersistedDefaultAudioEndpoint(pid={pid}) failed: 0x{:08X}",
                hr.0 as u32
            )))
        }
    }

    fn clear_all(&self) -> AudioResult<()> {
        type ClearFn = unsafe extern "system" fn(this: *mut c_void) -> HRESULT;
        let hr = unsafe {
            let func: ClearFn = std::mem::transmute(self.vtable_fn(self.clear_slot));
            func(self.ptr)
        };
        if hr.is_ok() {
            Ok(())
        } else {
            Err(AudioError::Policy(format!(
                "ClearAllPersistedApplicationDefaultEndpoints failed: 0x{:08X}",
                hr.0 as u32
            )))
        }
    }
}

#[cfg(windows)]
impl Drop for RawPolicyFactory {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            type ReleaseFn = unsafe extern "system" fn(this: *mut c_void) -> u32;
            unsafe {
                let release: ReleaseFn = std::mem::transmute(self.vtable_fn(2));
                release(self.ptr);
            }
        }
    }
}

/// Route a specific process ID's default playback audio to the given MMDevice endpoint ID.
#[cfg(windows)]
pub fn set_app_playback_endpoint(pid: u32, mmdevice_id: &str) -> AudioResult<()> {
    let _com = ComGuard::init_mta();
    let factory = RawPolicyFactory::acquire()?;
    let full_id = format_render_device_interface_id(mmdevice_id);
    factory.set_persisted_endpoint(pid, eRender, eConsole, Some(&full_id))?;
    factory.set_persisted_endpoint(pid, eRender, eMultimedia, Some(&full_id))?;
    Ok(())
}

/// Restore a specific process ID's playback audio back to Windows' system default endpoint.
#[cfg(windows)]
pub fn reset_app_playback_endpoint(pid: u32) -> AudioResult<()> {
    let _com = ComGuard::init_mta();
    let factory = RawPolicyFactory::acquire()?;
    factory.set_persisted_endpoint(pid, eRender, eConsole, None)?;
    factory.set_persisted_endpoint(pid, eRender, eMultimedia, None)?;
    let _ = factory.set_persisted_endpoint(pid, eRender, eCommunications, None);
    Ok(())
}

/// Query the currently persisted playback endpoint ID for a process (if any).
#[cfg(windows)]
pub fn get_app_playback_endpoint(pid: u32) -> AudioResult<Option<String>> {
    let _com = ComGuard::init_mta();
    let factory = RawPolicyFactory::acquire()?;
    let raw = factory.get_persisted_endpoint(pid, eRender, eConsole)?;
    Ok(raw.and_then(|s| extract_mmdevice_id(&s).or(Some(s))))
}

/// Clear ALL persisted per-application Windows audio endpoint overrides (emergency safety reset).
#[cfg(windows)]
pub fn clear_all_persisted_app_endpoints() -> AudioResult<()> {
    let _com = ComGuard::init_mta();
    let factory = RawPolicyFactory::acquire()?;
    factory.clear_all()
}

#[cfg(not(windows))]
pub fn set_app_playback_endpoint(_pid: u32, _mmdevice_id: &str) -> AudioResult<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn reset_app_playback_endpoint(_pid: u32) -> AudioResult<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn get_app_playback_endpoint(_pid: u32) -> AudioResult<Option<String>> {
    Ok(None)
}

#[cfg(not(windows))]
pub fn clear_all_persisted_app_endpoints() -> AudioResult<()> {
    Ok(())
}
