use crate::com::ComGuard;
use crate::devices::{create_enumerator, device_id_string};
use crate::error::AudioResult;
use crate::types::AudioApp;
use std::collections::BTreeMap;
use std::path::Path;

#[cfg(windows)]
use windows::core::{Interface, PWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, S_OK};
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    eRender, AudioSessionStateActive, AudioSessionStateExpired, IAudioSessionControl2,
    IAudioSessionManager2, DEVICE_STATE_ACTIVE,
};
#[cfg(windows)]
use windows::Win32::System::Com::CLSCTX_ALL;
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[cfg(windows)]
fn query_process_exe_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if ok && size > 0 {
            Some(String::from_utf16_lossy(&buf[..size as usize]))
        } else {
            None
        }
    }
}

fn derive_display_name(exe_path: Option<&str>, session_display: &str, app_id: &str) -> String {
    let cleaned_session = session_display.trim();
    if !cleaned_session.is_empty() && !cleaned_session.starts_with('@') {
        return cleaned_session.to_string();
    }

    let stem = exe_path
        .and_then(|p| Path::new(p).file_stem())
        .and_then(|s| s.to_str())
        .unwrap_or_else(|| app_id.trim_end_matches(".exe"));

    prettify_app_name(stem)
}

fn prettify_app_name(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "chrome" => "Google Chrome".into(),
        "msedge" => "Microsoft Edge".into(),
        "firefox" => "Firefox".into(),
        "brave" => "Brave Browser".into(),
        "opera" => "Opera".into(),
        "spotify" => "Spotify".into(),
        "discord" => "Discord".into(),
        "vlc" => "VLC Media Player".into(),
        "foobar2000" => "foobar2000".into(),
        "obs64" => "OBS Studio".into(),
        "steamwebhelper" => "Steam".into(),
        "tidal" => "TIDAL".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                None => "Unknown App".into(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        }
    }
}

/// Discover all running applications that currently have audio sessions on any active playback endpoint.
#[cfg(windows)]
pub fn list_audio_apps() -> AudioResult<Vec<AudioApp>> {
    let _com = ComGuard::init_mta();
    let enumerator = create_enumerator()?;
    let self_pid = std::process::id();

    let collection = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)? };
    let dev_count = unsafe { collection.GetCount()? };

    let mut grouped: BTreeMap<String, AudioApp> = BTreeMap::new();

    for dev_idx in 0..dev_count {
        let Ok(dev) = (unsafe { collection.Item(dev_idx) }) else {
            continue;
        };
        let dev_id = device_id_string(&dev).ok();
        let Ok(mgr) = (unsafe { dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }) else {
            continue;
        };
        let Ok(session_enum) = (unsafe { mgr.GetSessionEnumerator() }) else {
            continue;
        };
        let Ok(sess_count) = (unsafe { session_enum.GetCount() }) else {
            continue;
        };

        for s_idx in 0..sess_count {
            let Ok(ctrl) = (unsafe { session_enum.GetSession(s_idx) }) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };

            let state = unsafe { ctrl.GetState() }.unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired {
                continue;
            }
            // IsSystemSoundsSession returns S_OK if it IS system sounds, S_FALSE if it is a normal app.
            if unsafe { ctrl2.IsSystemSoundsSession() } == S_OK {
                continue;
            }
            let pid = unsafe { ctrl2.GetProcessId() }.unwrap_or(0);
            if pid == 0 || pid == self_pid {
                continue;
            }

            let exe_path = query_process_exe_path(pid);
            let Some(ref path_str) = exe_path else {
                continue;
            };

            let app_id = Path::new(path_str)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| format!("pid-{pid}"));

            // Never list VoxShunt itself even if spawned under a different PID.
            if app_id.contains("voxshunt") {
                continue;
            }

            let session_display = unsafe {
                ctrl.GetDisplayName()
                    .ok()
                    .and_then(|p| {
                        let s = p.to_string().ok();
                        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
                        s
                    })
                    .unwrap_or_default()
            };

            let is_playing = state == AudioSessionStateActive;

            let entry = grouped.entry(app_id.clone()).or_insert_with(|| AudioApp {
                app_id: app_id.clone(),
                display_name: derive_display_name(Some(path_str), &session_display, &app_id),
                exe_path: Some(path_str.clone()),
                pids: Vec::new(),
                is_playing: false,
                current_device_id: dev_id.clone(),
            });

            if !entry.pids.contains(&pid) {
                entry.pids.push(pid);
            }
            if is_playing {
                entry.is_playing = true;
                entry.current_device_id = dev_id.clone();
            }
        }
    }

    let mut apps: Vec<AudioApp> = grouped.into_values().collect();
    apps.sort_by(|a, b| {
        b.is_playing.cmp(&a.is_playing).then_with(|| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        })
    });

    Ok(apps)
}

#[cfg(not(windows))]
pub fn list_audio_apps() -> AudioResult<Vec<AudioApp>> {
    Ok(Vec::new())
}
