pub mod com;
pub mod devices;
pub mod engine;
pub mod error;
pub mod loopback;
pub mod policy;
pub mod render;
pub mod sessions;
pub mod types;

pub use com::wait_for_process_exit;
pub use devices::{get_default_playback_device_id, is_virtual_sink_name, list_playback_devices};
pub use engine::{AudioEngine, LedgerCallback, MeterCallback};
pub use error::{AudioError, AudioResult};
pub use loopback::{ProcessLoopbackCapture, ENGINE_CHANNELS, ENGINE_SAMPLE_RATE};
pub use policy::{
    clear_all_persisted_app_endpoints, get_app_playback_endpoint, reset_app_playback_endpoint,
    set_app_playback_endpoint,
};
pub use render::WasapiRenderStream;
pub use sessions::list_audio_apps;
pub use types::{
    AudioApp, AudioDevice, EngineStatus, ProfileConfig, ProfileMeterUpdate, RoutingRule,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::{extract_mmdevice_id, format_render_device_interface_id};

    #[test]
    fn render_device_interface_id_roundtrips_cleanly() {
        let bare = "{0.0.0.00000000}.{076c8ef5-7a32-4f0a-922f-ccdf08f5f902}";
        let formatted = format_render_device_interface_id(bare);
        assert_eq!(
            formatted,
            r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{076c8ef5-7a32-4f0a-922f-ccdf08f5f902}#{e6327cad-dcec-4949-ae8a-991e976a79d2}"
        );
        // Calling format on an already-formatted ID is idempotent.
        assert_eq!(format_render_device_interface_id(&formatted), formatted);
        assert_eq!(extract_mmdevice_id(&formatted).as_deref(), Some(bare));
        assert_eq!(extract_mmdevice_id("   "), None);
    }

    #[test]
    fn virtual_sink_detection_matches_common_drivers() {
        assert!(is_virtual_sink_name("CABLE Input (VB-Audio Virtual Cable)"));
        assert!(is_virtual_sink_name("Speakers (Steam Streaming Speakers)"));
        assert!(is_virtual_sink_name("Virtual Audio Driver (WDM)"));
        assert!(is_virtual_sink_name(
            "VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)"
        ));
        assert!(!is_virtual_sink_name("Speakers (Scarlett Solo USB)"));
        assert!(!is_virtual_sink_name("Realtek HD Audio 2nd output"));
    }
}
