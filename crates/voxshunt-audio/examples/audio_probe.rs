use voxshunt_audio::{
    get_app_playback_endpoint, list_audio_apps, list_playback_devices, reset_app_playback_endpoint,
    set_app_playback_endpoint,
};

fn main() {
    println!("=== VoxShunt Windows Audio Probe ===\n");

    let devices = list_playback_devices().expect("Failed to list playback devices");
    println!("Playback Devices ({}):", devices.len());
    for d in &devices {
        let flags = format!(
            "{}{}",
            if d.is_default { " [DEFAULT]" } else { "" },
            if d.is_virtual_candidate {
                " [VIRTUAL SINK CANDIDATE]"
            } else {
                ""
            }
        );
        println!("  - {}{}\n      ID: {}", d.name, flags, d.id);
    }

    println!("\nActive Audio Apps:");
    let apps = list_audio_apps().expect("Failed to list audio apps");
    if apps.is_empty() {
        println!("  (no active audio sessions right now)");
    } else {
        for app in &apps {
            println!(
                "  - {} ({}) pids={:?} playing={}",
                app.display_name, app.app_id, app.pids, app.is_playing
            );
        }
    }

    // Safe non-invasive policy routing roundtrip test on THIS probe process's own PID.
    if let Some(sink) = devices.iter().find(|d| d.is_virtual_candidate) {
        let my_pid = std::process::id();
        println!(
            "\nTesting IAudioPolicyConfigFactory roundtrip on self PID {my_pid} -> {} ...",
            sink.name
        );
        set_app_playback_endpoint(my_pid, &sink.id).expect("set_app_playback_endpoint failed");
        let readback = get_app_playback_endpoint(my_pid).expect("get_app_playback_endpoint failed");
        println!("  Readback after set: {:?}", readback);
        assert_eq!(
            readback.as_deref(),
            Some(sink.id.as_str()),
            "Policy roundtrip mismatch!"
        );
        reset_app_playback_endpoint(my_pid).expect("reset_app_playback_endpoint failed");
        let after_reset = get_app_playback_endpoint(my_pid)
            .expect("get_app_playback_endpoint after reset failed");
        println!("  Readback after reset: {:?}", after_reset);
        assert!(after_reset.is_none(), "Expected None after reset");
        println!("  SUCCESS: Per-app routing verified cleanly on this Windows build!");
    } else {
        println!("\nNo virtual sink candidate found to test policy roundtrip.");
    }
}
