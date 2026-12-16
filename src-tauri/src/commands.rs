use crate::config::{save_config, AppConfig};
use parking_lot::Mutex;
use serde::Serialize;
use tauri::State;
use voxshunt_audio::{
    list_audio_apps, list_playback_devices, AudioApp, AudioDevice, AudioEngine, EngineStatus,
    ProfileConfig, RoutingRule,
};
use voxshunt_dsp::{builtin_presets, EqConfig, EqPreset, ProfileDspParams};

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub engine: AudioEngine,
}

#[derive(Debug, Clone, Serialize)]
pub struct FullStatePayload {
    pub config: AppConfig,
    pub devices: Vec<AudioDevice>,
    pub apps: Vec<AudioApp>,
    pub status: EngineStatus,
    pub builtin_presets: Vec<EqPreset>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvironmentSnapshot {
    pub devices: Vec<AudioDevice>,
    pub apps: Vec<AudioApp>,
    pub status: EngineStatus,
}

#[tauri::command]
pub fn get_full_state(state: State<'_, AppState>) -> Result<FullStatePayload, String> {
    let config = state.config.lock().clone();
    let devices = list_playback_devices().map_err(|e| e.to_string())?;
    let apps = list_audio_apps().map_err(|e| e.to_string())?;
    let status = state.engine.status();
    Ok(FullStatePayload {
        config,
        devices,
        apps,
        status,
        builtin_presets: builtin_presets(),
    })
}

#[tauri::command]
pub fn refresh_audio_environment(
    state: State<'_, AppState>,
) -> Result<EnvironmentSnapshot, String> {
    state.engine.trigger_reconcile();
    let devices = list_playback_devices().map_err(|e| e.to_string())?;
    let apps = list_audio_apps().map_err(|e| e.to_string())?;
    let status = state.engine.status();
    Ok(EnvironmentSnapshot {
        devices,
        apps,
        status,
    })
}

#[tauri::command]
pub fn set_engine_running(
    state: State<'_, AppState>,
    running: bool,
) -> Result<EngineStatus, String> {
    if running {
        state.engine.start().map_err(|e| e.to_string())?;
    } else {
        state.engine.stop();
    }
    Ok(state.engine.status())
}

#[tauri::command]
pub fn set_virtual_sink(
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> Result<FullStatePayload, String> {
    let cfg = {
        let mut cfg = state.config.lock();
        cfg.virtual_sink_id = device_id;
        save_config(&cfg)?;
        cfg.clone()
    };

    state
        .engine
        .apply_configuration(cfg.virtual_sink_id.clone(), &cfg.profiles, &cfg.rules);

    if cfg.virtual_sink_id.is_none() {
        state.engine.stop();
    }

    get_full_state(state)
}

#[tauri::command]
pub fn update_settings(
    state: State<'_, AppState>,
    minimize_to_tray: bool,
    auto_start_engine: bool,
) -> Result<AppConfig, String> {
    let mut cfg = state.config.lock();
    cfg.minimize_to_tray = minimize_to_tray;
    cfg.auto_start_engine = auto_start_engine;
    save_config(&cfg)?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn create_profile(
    state: State<'_, AppState>,
    name: String,
    color: String,
) -> Result<AppConfig, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Profile name cannot be empty".into());
    }

    let slug_base: String = trimmed
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug_base = slug_base.trim_matches('-').to_string();
    let slug_base = if slug_base.is_empty() {
        "profile".to_string()
    } else {
        slug_base
    };

    let cfg = {
        let mut cfg = state.config.lock();
        let mut id = slug_base.clone();
        let mut suffix = 2u32;
        while cfg.profiles.iter().any(|p| p.id == id) {
            id = format!("{slug_base}-{suffix}");
            suffix += 1;
        }

        cfg.profiles.push(ProfileConfig {
            id,
            name: trimmed.to_string(),
            color,
            target_device_id: None,
            dsp: ProfileDspParams {
                volume: 1.0,
                muted: false,
                eq: EqConfig::flat(),
            },
            active_preset_id: Some("flat".into()),
        });
        save_config(&cfg)?;
        cfg.clone()
    };

    state
        .engine
        .apply_configuration(cfg.virtual_sink_id.clone(), &cfg.profiles, &cfg.rules);
    Ok(cfg)
}

#[tauri::command]
pub fn update_profile_meta(
    state: State<'_, AppState>,
    profile_id: String,
    name: String,
    color: String,
) -> Result<AppConfig, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Profile name cannot be empty".into());
    }
    let mut cfg = state.config.lock();
    let prof = cfg
        .profiles
        .iter_mut()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| format!("Profile '{profile_id}' not found"))?;
    prof.name = trimmed.to_string();
    prof.color = color;
    save_config(&cfg)?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, profile_id: String) -> Result<AppConfig, String> {
    let cfg = {
        let mut cfg = state.config.lock();
        if cfg.profiles.len() <= 1 {
            return Err("At least one audio profile must remain".into());
        }
        cfg.profiles.retain(|p| p.id != profile_id);
        cfg.rules.retain(|r| r.profile_id != profile_id);
        save_config(&cfg)?;
        cfg.clone()
    };

    state
        .engine
        .apply_configuration(cfg.virtual_sink_id.clone(), &cfg.profiles, &cfg.rules);
    Ok(cfg)
}

#[tauri::command]
pub fn set_profile_target_device(
    state: State<'_, AppState>,
    profile_id: String,
    target_device_id: Option<String>,
) -> Result<AppConfig, String> {
    let cfg = {
        let mut cfg = state.config.lock();
        let prof = cfg
            .profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| format!("Profile '{profile_id}' not found"))?;
        prof.target_device_id = target_device_id.clone();
        save_config(&cfg)?;
        cfg.clone()
    };

    state
        .engine
        .set_profile_target_device(&profile_id, target_device_id);
    Ok(cfg)
}

#[tauri::command]
pub fn update_profile_dsp(
    state: State<'_, AppState>,
    profile_id: String,
    dsp: ProfileDspParams,
    active_preset_id: Option<String>,
) -> Result<(), String> {
    // Immediate lock-free push to real-time DSP thread first for zero-lag slider feel.
    state.engine.update_profile_dsp(&profile_id, dsp.clone());

    let mut cfg = state.config.lock();
    if let Some(prof) = cfg.profiles.iter_mut().find(|p| p.id == profile_id) {
        prof.dsp = dsp;
        prof.active_preset_id = active_preset_id;
        save_config(&cfg)?;
    }
    Ok(())
}

#[tauri::command]
pub fn assign_app_to_profile(
    state: State<'_, AppState>,
    app_id: String,
    display_name: String,
    profile_id: Option<String>,
) -> Result<AppConfig, String> {
    let canonical = app_id.trim().to_ascii_lowercase();
    if canonical.is_empty() {
        return Err("Application ID cannot be empty".into());
    }

    let cfg = {
        let mut cfg = state.config.lock();
        cfg.rules
            .retain(|r| !r.app_id.eq_ignore_ascii_case(&canonical));

        if let Some(pid) = profile_id {
            if !cfg.profiles.iter().any(|p| p.id == pid) {
                return Err(format!("Profile '{pid}' not found"));
            }
            cfg.rules.push(RoutingRule {
                app_id: canonical,
                display_name,
                profile_id: pid,
            });
        }
        save_config(&cfg)?;
        cfg.clone()
    };

    state
        .engine
        .apply_configuration(cfg.virtual_sink_id.clone(), &cfg.profiles, &cfg.rules);
    Ok(cfg)
}

#[tauri::command]
pub fn save_custom_preset(
    state: State<'_, AppState>,
    name: String,
    description: String,
    config: EqConfig,
) -> Result<AppConfig, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Preset name cannot be empty".into());
    }
    let slug: String = trimmed
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let id = format!("custom-{}", slug.trim_matches('-'));

    let mut cfg = state.config.lock();
    cfg.custom_presets.retain(|p| p.id != id);
    cfg.custom_presets.push(EqPreset {
        id,
        name: trimmed.to_string(),
        description: if description.trim().is_empty() {
            "User-saved EQ curve".into()
        } else {
            description.trim().to_string()
        },
        config,
    });
    save_config(&cfg)?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn delete_custom_preset(
    state: State<'_, AppState>,
    preset_id: String,
) -> Result<AppConfig, String> {
    let mut cfg = state.config.lock();
    cfg.custom_presets.retain(|p| p.id != preset_id);
    save_config(&cfg)?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn emergency_reset_routing(state: State<'_, AppState>) -> Result<EngineStatus, String> {
    state
        .engine
        .emergency_reset_all_routing()
        .map_err(|e| e.to_string())?;
    Ok(state.engine.status())
}

#[tauri::command]
pub fn quit_app(app: tauri::AppHandle, state: State<'_, AppState>) {
    state.engine.stop();
    app.exit(0);
}
