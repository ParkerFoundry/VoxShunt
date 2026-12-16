use crate::commands::AppState;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Open VoxShunt Mixer", true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(
        app,
        "toggle_engine",
        "Start / Stop Audio Engine",
        true,
        None::<&str>,
    )?;
    let reset_item = MenuItem::with_id(
        app,
        "reset_routing",
        "Reset All Windows Routing",
        true,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(
        app,
        "quit",
        "Quit VoxShunt (Restore Audio)",
        true,
        None::<&str>,
    )?;

    let menu = Menu::with_items(
        app,
        &[&show_item, &toggle_item, &reset_item, &sep, &quit_item],
    )?;

    let icon = Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    TrayIconBuilder::with_id("voxshunt-tray")
        .icon(icon)
        .tooltip("VoxShunt — Audio Router & EQ Mixer")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "toggle_engine" => {
                let state = app.state::<AppState>();
                let status = state.engine.status();
                if status.running {
                    state.engine.stop();
                } else {
                    let _ = state.engine.start();
                }
                let _ = app.emit("voxshunt://state-changed", ());
            }
            "reset_routing" => {
                let state = app.state::<AppState>();
                let _ = state.engine.emergency_reset_all_routing();
                let _ = app.emit("voxshunt://state-changed", ());
            }
            "quit" => {
                let state = app.state::<AppState>();
                state.engine.stop();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}
