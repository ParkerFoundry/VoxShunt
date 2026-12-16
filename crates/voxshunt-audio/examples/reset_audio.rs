use voxshunt_audio::{
    clear_all_persisted_app_endpoints, get_app_playback_endpoint, list_audio_apps,
    list_playback_devices,
};

fn main() {
    println!("=== VoxShunt Audio Diagnostics & Recovery ===\n");

    let devices = list_playback_devices().expect("Failed to list playback devices");
    println!("Playback Devices:");
    for d in &devices {
        println!(
            "  - {} {} (id={})",
            d.name,
            if d.is_default { "[DEFAULT]" } else { "" },
            d.id
        );
    }

    println!("\nActive Audio Apps BEFORE reset:");
    if let Ok(apps) = list_audio_apps() {
        for app in &apps {
            let persisted: Vec<_> = app
                .pids
                .iter()
                .map(|&pid| (pid, get_app_playback_endpoint(pid).ok().flatten()))
                .collect();
            println!(
                "  - {} ({}) playing={} current_dev={:?} persisted={:?}",
                app.display_name, app.app_id, app.is_playing, app.current_device_id, persisted
            );
        }
    }

    println!("\nCalling ClearAllPersistedApplicationDefaultEndpoints()...");
    match clear_all_persisted_app_endpoints() {
        Ok(()) => println!("  SUCCESS: Cleared all persisted per-app audio endpoints!"),
        Err(e) => println!("  ERROR: {e}"),
    }

    std::thread::sleep(std::time::Duration::from_millis(250));

    println!("\nActive Audio Apps AFTER reset:");
    if let Ok(apps) = list_audio_apps() {
        for app in &apps {
            let persisted: Vec<_> = app
                .pids
                .iter()
                .map(|&pid| (pid, get_app_playback_endpoint(pid).ok().flatten()))
                .collect();
            println!(
                "  - {} ({}) playing={} current_dev={:?} persisted={:?}",
                app.display_name, app.app_id, app.is_playing, app.current_device_id, persisted
            );
        }
    }
}
