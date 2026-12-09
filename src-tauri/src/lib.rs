mod commands;
mod config;
mod errors;
mod ops;
mod sso;
mod store;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .setup(|app| {
      use tauri::Manager;
      app.manage(tauri::async_runtime::block_on(commands::AppState::new()));
      Ok(())
    })
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_opener::init())
    .invoke_handler(tauri::generate_handler![
      commands::list_items,
      commands::get_preview,
      commands::rename_entry,
      commands::delete_entry,
      commands::start_login_cmd,
      commands::finish_login_cmd,
      commands::download_object,
    ])
    .run(tauri::generate_context!())
    .expect("error while building tauri application");
}
