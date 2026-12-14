mod commands;
mod config;
mod errors;
mod keys;
mod ops;
mod sso;
mod store;
mod update;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .setup(|app| {
      use tauri::Manager;
      app.manage(tauri::async_runtime::block_on(commands::AppState::new()));
      // 개발 실행 중에는 배포본 업데이트를 묻지 않는다.
      if !cfg!(debug_assertions) {
        tauri::async_runtime::spawn(update::check(app.handle().clone()));
      }
      Ok(())
    })
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .invoke_handler(tauri::generate_handler![
      commands::list_items,
      commands::get_preview,
      commands::rename_entry,
      commands::delete_entry,
      commands::delete_entries,
      commands::start_login,
      commands::finish_login,
      commands::logout,
      commands::key_login,
      commands::key_account,
      commands::download_object,
      commands::save_csv,
      commands::create_folder,
      commands::prepare_upload,
      commands::upload_file,
    ])
    .run(tauri::generate_context!())
    .expect("error while building tauri application");
}
