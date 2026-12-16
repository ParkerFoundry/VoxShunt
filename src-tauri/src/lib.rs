mod commands;
mod config;
mod tray;
mod watchdog;

use commands::AppState;
use config::{load_config, load_recovery_pids, save_recovery_pids};
use parking_lot::Mutex;
use std::sync::Arc;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use voxshunt_audio::AudioEngine;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Fast path: when spawned as the detached crash/kill watchdog, do not initialize Tauri/WebView2.
    if watchdog::maybe_run_watchdog_mode() {
        return;
    }

    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "voxshunt=info,voxshunt_audio=info".into()),
        )
        .try_init();

    let initial_config = load_config();

    // Crash recovery: restore any PIDs left routed by an unexpected previous exit.
    let orphaned = load_recovery_pids();
    if !orphaned.is_empty() {
        tracing::info!(
            count = orphaned.len(),
            "Recovering Windows audio endpoints from previous session ledger"
        );
        AudioEngine::recover_orphaned_routes(&orphaned, initial_config.virtual_sink_id.as_deref());
        save_recovery_pids(&[]);
    }

    // Spawn detached out-of-process watchdog so Ctrl+C, Task Manager, or crashes still restore audio.
    watchdog::spawn_watchdog();

    let app = tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();

            let meter_handle = handle.clone();
            let meter_cb = Arc::new(move |updates| {
                if let Some(win) = meter_handle.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.emit("voxshunt://meters", &updates);
                    }
                }
            });

            let ledger_cb = Arc::new(move |pids: Vec<u32>| {
                save_recovery_pids(&pids);
            });

            let engine = AudioEngine::new(Some(meter_cb), Some(ledger_cb))
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            engine.apply_configuration(
                initial_config.virtual_sink_id.clone(),
                &initial_config.profiles,
                &initial_config.rules,
            );

            if initial_config.auto_start_engine && initial_config.virtual_sink_id.is_some() {
                if let Err(e) = engine.start() {
                    tracing::warn!("Auto-start engine skipped: {e}");
                }
            }

            app.manage(AppState {
                config: Mutex::new(initial_config),
                engine,
            });

            tray::setup_tray(&handle)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<AppState>();
                let minimize = state.config.lock().minimize_to_tray;
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    state.engine.stop();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_full_state,
            commands::refresh_audio_environment,
            commands::set_engine_running,
            commands::set_virtual_sink,
            commands::update_settings,
            commands::create_profile,
            commands::update_profile_meta,
            commands::delete_profile,
            commands::set_profile_target_device,
            commands::update_profile_dsp,
            commands::assign_app_to_profile,
            commands::save_custom_preset,
            commands::delete_custom_preset,
            commands::emergency_reset_routing,
            commands::quit_app,
        ])
        .build(tauri::generate_context!())
        .expect("error while building VoxShunt application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            let state = app_handle.state::<AppState>();
            state.engine.stop();
        }
    });
}
