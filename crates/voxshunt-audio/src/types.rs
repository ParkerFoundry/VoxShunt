use serde::{Deserialize, Serialize};
use voxshunt_dsp::{MeterSnapshot, ProfileDspParams};

/// An active Windows audio playback endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    /// True if the device name looks like a virtual audio sink (VB-Cable, Virtual Audio Driver, Steam Streaming, etc.).
    pub is_virtual_candidate: bool,
}

/// A running Windows application that has (or recently had) an audio session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioApp {
    /// Canonical lowercase executable filename, e.g. "spotify.exe".
    pub app_id: String,
    /// Human-friendly display name, e.g. "Spotify".
    pub display_name: String,
    pub exe_path: Option<String>,
    pub pids: Vec<u32>,
    /// True if at least one session is currently in AudioSessionStateActive.
    pub is_playing: bool,
    /// Endpoint ID where Windows currently holds the session.
    pub current_device_id: Option<String>,
}

/// User-configured audio profile (virtual channel strip).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub id: String,
    pub name: String,
    /// Hex accent color for the profile badge.
    pub color: String,
    /// Target physical playback device ID. `None` falls back to Windows default playback device.
    pub target_device_id: Option<String>,
    pub dsp: ProfileDspParams,
    pub active_preset_id: Option<String>,
}

/// Persistent app-to-profile assignment rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingRule {
    pub app_id: String,
    pub display_name: String,
    pub profile_id: String,
}

/// Live audio engine status summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineStatus {
    pub running: bool,
    pub virtual_sink_id: Option<String>,
    pub virtual_sink_name: Option<String>,
    pub active_captures: usize,
    pub active_renders: usize,
    pub sample_rate: u32,
    pub last_error: Option<String>,
}

impl Default for EngineStatus {
    fn default() -> Self {
        Self {
            running: false,
            virtual_sink_id: None,
            virtual_sink_name: None,
            active_captures: 0,
            active_renders: 0,
            sample_rate: 48_000,
            last_error: None,
        }
    }
}

/// Meter update broadcast per profile at ~30 Hz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileMeterUpdate {
    pub profile_id: String,
    pub meter: MeterSnapshot,
}
