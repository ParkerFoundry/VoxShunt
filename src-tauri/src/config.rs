use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use voxshunt_audio::{list_playback_devices, ProfileConfig, RoutingRule};
use voxshunt_dsp::{EqConfig, EqPreset, ProfileDspParams};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub virtual_sink_id: Option<String>,
    pub minimize_to_tray: bool,
    pub auto_start_engine: bool,
    pub profiles: Vec<ProfileConfig>,
    pub rules: Vec<RoutingRule>,
    #[serde(default)]
    pub custom_presets: Vec<EqPreset>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let detected_sink = list_playback_devices().ok().and_then(|devs| {
            devs.into_iter()
                .find(|d| d.is_virtual_candidate)
                .map(|d| d.id)
        });

        Self {
            virtual_sink_id: detected_sink,
            minimize_to_tray: true,
            auto_start_engine: true,
            profiles: default_profiles(),
            rules: Vec::new(),
            custom_presets: Vec::new(),
        }
    }
}

pub fn default_profiles() -> Vec<ProfileConfig> {
    vec![
        ProfileConfig {
            id: "game".into(),
            name: "Game".into(),
            color: "#D89B3C".into(),
            target_device_id: None,
            dsp: ProfileDspParams {
                volume: 1.0,
                muted: false,
                eq: EqConfig::flat(),
            },
            active_preset_id: Some("flat".into()),
        },
        ProfileConfig {
            id: "music".into(),
            name: "Music".into(),
            color: "#5BA87A".into(),
            target_device_id: None,
            dsp: ProfileDspParams {
                volume: 1.0,
                muted: false,
                eq: EqConfig::flat(),
            },
            active_preset_id: Some("flat".into()),
        },
        ProfileConfig {
            id: "chat".into(),
            name: "Chat".into(),
            color: "#4E8CC2".into(),
            target_device_id: None,
            dsp: ProfileDspParams {
                volume: 1.0,
                muted: false,
                eq: EqConfig::flat(),
            },
            active_preset_id: Some("flat".into()),
        },
        ProfileConfig {
            id: "media".into(),
            name: "Media".into(),
            color: "#C46A42".into(),
            target_device_id: None,
            dsp: ProfileDspParams {
                volume: 1.0,
                muted: false,
                eq: EqConfig::flat(),
            },
            active_preset_id: Some("flat".into()),
        },
    ]
}

pub fn config_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("VoxShunt")
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

fn ledger_path() -> PathBuf {
    config_dir().join("active_routes.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut parsed) = serde_json::from_str::<AppConfig>(&raw) {
            if parsed.profiles.is_empty() {
                parsed.profiles = default_profiles();
            }
            if parsed.virtual_sink_id.is_none() {
                parsed.virtual_sink_id = list_playback_devices().ok().and_then(|devs| {
                    devs.into_iter()
                        .find(|d| d.is_virtual_candidate)
                        .map(|d| d.id)
                });
            }
            return parsed;
        }
    }
    let cfg = AppConfig::default();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(config_path(), json).map_err(|e| format!("Failed to write config: {e}"))?;
    Ok(())
}

/// Read PIDs left routed by an unexpected crash on a previous run.
pub fn load_recovery_pids() -> Vec<u32> {
    let path = ledger_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<u32>>(&raw).unwrap_or_default()
}

/// Persist the active routed PID list so crash recovery can cleanly restore Windows audio.
pub fn save_recovery_pids(pids: &[u32]) {
    let dir = config_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if pids.is_empty() {
        let _ = fs::remove_file(ledger_path());
    } else if let Ok(json) = serde_json::to_string(pids) {
        let _ = fs::write(ledger_path(), json);
    }
}
