pub mod commands;
pub mod icons;
pub mod library;
pub mod magnet;
pub mod model;
pub mod settings;

use std::sync::Mutex;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            app.manage(commands::AppState { library: Mutex::new(None), config_dir });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_theme,
            commands::open_library,
            commands::reopen_last_library,
            commands::get_snapshot,
            commands::add_links,
            commands::create_folder,
            commands::update_entry,
            commands::move_entry,
            commands::delete_entry,
            commands::set_icon_from_file,
            commands::clear_icon,
            commands::icon_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
