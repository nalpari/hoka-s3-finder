use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::UpdaterExt;

/// 켤 때 새 버전이 있으면 묻고, 수락하면 받아서 설치한 뒤 다시 시작한다.
/// 확인·설치 실패(오프라인, 아직 릴리즈 없음 등)로 앱 사용을 막지 않도록 로그만 남긴다.
pub async fn check(app: AppHandle) {
  if let Err(e) = run(&app).await {
    eprintln!("업데이트 확인 실패: {e}");
  }
}

async fn run(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
  let Some(update) = app.updater()?.check().await? else {
    return Ok(());
  };
  let (tx, rx) = tokio::sync::oneshot::channel();
  app
    .dialog()
    .message(format!(
      "새 버전 {}이 있습니다. 지금 업데이트할까요?\n(현재 버전 {})\n\n업데이트하면 앱이 다시 시작됩니다.",
      update.version, update.current_version
    ))
    .title("업데이트")
    .buttons(MessageDialogButtons::OkCancelCustom("업데이트".into(), "나중에".into()))
    .show(move |ok| {
      let _ = tx.send(ok);
    });
  if !rx.await.unwrap_or(false) {
    return Ok(());
  }
  // 윈도우는 설치 프로그램을 띄우면서 앱이 스스로 종료되고, 맥은 여기서 다시 시작한다.
  if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
    // 사용자가 수락한 뒤의 실패는 로그만으로는 알 수 없으니 창으로 알린다.
    app
      .dialog()
      .message(format!("업데이트를 완료하지 못했습니다. 앱을 다시 열어 재시도해 주세요.\n\n{e}"))
      .title("업데이트 실패")
      .show(|_| {});
    return Err(e);
  }
  app.restart();
}
