#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod state;
mod watcher;
mod windows;

use state::AppState;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, RunEvent, WindowEvent,
};

/// Passed by the Windows startup entry.
const HIDDEN: &str = "--hidden";

fn main() {
    let app = tauri::Builder::default()
        // Must be first: a second launch only brings up the running copy.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| windows::show_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![HIDDEN])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::pick_vault,
            commands::set_vault,
            commands::capture_options,
            commands::capture,
            commands::update_entry,
            commands::delete_entry,
            commands::dashboard,
            commands::add_item,
            commands::set_task_done,
            commands::carry_over,
            commands::logs,
            commands::day_text,
            commands::project_create,
            commands::project_rename,
            commands::project_archive,
            commands::category_add,
            commands::category_rename,
            commands::category_archive,
            commands::review_preview,
            commands::review_write,
            commands::review_reflect,
            commands::open_note,
            commands::save_preferences,
            commands::hide_capture,
            commands::mark,
        ])
        .setup(setup)
        .on_window_event(|window, event| {
            // The capture window is only ever hidden, so the shortcut stays instant.
            if let (windows::CAPTURE, WindowEvent::CloseRequested { api, .. }) = (window.label(), event) {
                api.prevent_close();
                if let Some(window) = window.app_handle().get_webview_window(windows::CAPTURE) {
                    windows::conceal(&window);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("logME could not start");

    app.run(|_, event| {
        // Closing the main window leaves logME in the tray. Quit passes an exit code.
        if let RunEvent::ExitRequested { api, code: None, .. } = event {
            api.prevent_exit();
        }
    });
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let state = AppState::load(&handle)?;
    let shortcut = state.settings().shortcut.clone();
    app.manage(state);
    tray(&handle)?;

    if let Err(e) = windows::register_shortcut(&handle, &shortcut) {
        handle.state::<AppState>().set_shortcut_error(Some(e));
        let handle = handle.clone();
        std::thread::spawn(move || windows::retry_shortcut(&handle));
    }
    if std::env::args().any(|a| a == HIDDEN) {
        windows::create_capture(&handle)?;
    } else {
        // The capture window is created once this one has loaded.
        windows::create_main(&handle)?;
    }
    std::thread::spawn(move || state::start_vault(&handle));
    Ok(())
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let capture = MenuItem::with_id(app, "capture", "Quick capture", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open logME", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip("logME")
        .menu(&Menu::with_items(app, &[&capture, &open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => windows::show_capture(app),
            "open" => windows::show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                windows::show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
