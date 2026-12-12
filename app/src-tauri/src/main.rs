// Hide the console window on release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;

use api::AppState;

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            api::open_style,
            api::preview,
            api::ui_event,
            api::props,
            api::props_save,
            api::fs_list,
            api::images,
            api::image,
            api::image_save,
            api::samples
        ])
        .run(tauri::generate_context!())
        .expect("error while running msstyles studio");
}
