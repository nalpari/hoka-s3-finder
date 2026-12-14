use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde_json::{json, Value};
use tauri::ipc::Channel;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::errors::{respond, AppError};

// 켤 때 확인과 설정의 수동 확인·설치가 겹치면 확인 창·설치가 둘 돌 수 있어 한 번에 하나만 돌린다.
static BUSY: AtomicBool = AtomicBool::new(false);
// 수동 확인에서 찾은 새 버전. [지금 업데이트]가 이것을 받아 설치한다.
static FOUND: Mutex<Option<Update>> = Mutex::new(None);

struct Busy;
impl Busy {
  fn take() -> Option<Busy> {
    // then_some이면 실패할 때도 Busy를 만들었다 버려 Drop이 남의 잠금을 푼다.
    (!BUSY.swap(true, Ordering::SeqCst)).then(|| Busy)
  }
}
impl Drop for Busy {
  fn drop(&mut self) {
    BUSY.store(false, Ordering::SeqCst);
  }
}

fn op(e: impl std::fmt::Display) -> AppError {
  AppError::Op(e.to_string())
}
fn already() -> AppError {
  AppError::Op("이미 확인 중입니다".into())
}

/// 켤 때 새 버전이 있으면 묻고, 수락하면 받아서 설치한 뒤 다시 시작한다.
/// 확인·설치 실패(오프라인, 아직 릴리즈 없음 등)로 앱 사용을 막지 않도록 로그만 남긴다.
pub async fn check(app: AppHandle) {
  let Some(_busy) = Busy::take() else { return };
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

// 새 버전이 있으면 { version }, 최신이면 null.
async fn find(app: &AppHandle) -> Result<Value, AppError> {
  let _busy = Busy::take().ok_or_else(already)?;
  let found = app.updater().map_err(op)?.check().await.map_err(op)?;
  let out = found.as_ref().map_or(Value::Null, |u| json!({ "version": u.version }));
  *FOUND.lock().unwrap() = found;
  Ok(out)
}

// 받은 비율(0~100)을 바뀔 때만 화면에 보낸다. 다 받으면 설치하고 다시 시작한다(윈도우는 설치 프로그램이 앱을 닫는다).
async fn install(app: &AppHandle, progress: Channel<u32>) -> Result<Value, AppError> {
  let _busy = Busy::take().ok_or_else(already)?;
  let update = FOUND.lock().unwrap().take().ok_or_else(|| AppError::Op("업데이트 확인을 다시 눌러 주세요".into()))?;
  let (mut got, mut shown) = (0u64, None);
  let on_chunk = |n: usize, total: Option<u64>| {
    got += n as u64;
    let pct = total.filter(|t| *t > 0).map(|t| (got * 100 / t).min(100) as u32);
    if pct.is_some() && pct != shown {
      shown = pct;
      let _ = progress.send(pct.unwrap_or(0));
    }
  };
  update.download_and_install(on_chunk, || {}).await.map_err(op)?;
  app.restart();
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Value, ()> {
  Ok(respond(find(&app).await, "업데이트 확인"))
}

#[tauri::command]
pub async fn install_update(app: AppHandle, progress: Channel<u32>) -> Result<Value, ()> {
  Ok(respond(install(&app, progress).await, "업데이트"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn only_one_check_at_a_time() {
    let first = Busy::take();
    assert!(first.is_some());
    assert!(Busy::take().is_none());
    assert!(Busy::take().is_none()); // 거절된 요청이 잠금을 풀지 않는다
    drop(first);
    assert!(Busy::take().is_some());
  }
}
