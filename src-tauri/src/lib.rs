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
    // 올리기 명령이 실제로 끌어다 놓은 파일만 읽도록, 드롭 경로를 화면을 거치지 않고 Rust가 직접 받아 둔다.
    .on_window_event(|window, event| {
      use tauri::Manager;
      if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event
        && let Some(state) = window.try_state::<commands::AppState>()
      {
        // 덮어쓰지 않고 쌓는다. 올리는 중에 다른 파일을 놓아도(화면은 막지만 이 이벤트는 온다) 남은 파일이 거절되지 않게.
        state.dropped.lock().unwrap().extend(paths.iter().cloned());
      }
    })
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .invoke_handler(tauri::generate_handler![
      commands::list_items,
      commands::get_preview,
      commands::rename_entry,
      commands::delete_entries,
      update::check_update,
      update::install_update,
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
