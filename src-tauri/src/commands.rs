use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aws_sdk_s3::presigning::PresigningConfig;
use serde_json::{json, Value};
use tokio::io::AsyncRead;

use crate::config::{get_bucket, CONFIG};
use crate::errors::{respond, AppError};
use crate::ops::{self, Store};
use crate::sso::{self, AwsSso, token_path, PendingLogin, RoleCache, SsoApi};
use crate::store::{iso_millis, S3Store};

const TEXT_BYTES: u64 = 102_400;
const URL_SECONDS: u64 = 300;

pub struct AppState {
  pub sso: Arc<dyn SsoApi>,
  pub roles: RoleCache,
  pub pending: Mutex<Option<PendingLogin>>, // client secret·device code는 Rust에만 둔다
  pub s3_config_base: aws_config::SdkConfig,
}

impl AppState {
  // shortcut: 폐기 예정 별칭(ProfileFiles) 사용, 대체 타입은 aws-runtime 의존이 필요하니 SDK가 별칭을 없앨 때 교체
  #[allow(deprecated)]
  pub async fn new() -> Self {
    use aws_config::profile::profile_file::{ProfileFileKind, ProfileFiles};
    // ~/.aws는 읽지 않는다(개발용 프로필 접속 제외): 빈 프로필 파일 목록, 자격 증명 없음.
    let base = aws_config::defaults(aws_config::BehaviorVersion::latest())
      .profile_files(ProfileFiles::builder().with_contents(ProfileFileKind::Config, "").build())
      .no_credentials()
      .region(aws_config::Region::new(CONFIG.region.clone()))
      .load()
      .await;
    // SDK는 빈 리전이면 던지므로 SSO 값이 비어 있으면 버킷 리전으로 대신한다.
    let sso_region = aws_config::Region::new(if CONFIG.sso.region.is_empty() { CONFIG.region.clone() } else { CONFIG.sso.region.clone() });
    let oidc = aws_sdk_ssooidc::config::Builder::from(&base).region(sso_region.clone()).build();
    let sso = aws_sdk_sso::config::Builder::from(&base).region(sso_region).build();
    Self {
      sso: Arc::new(AwsSso { oidc: aws_sdk_ssooidc::Client::from_conf(oidc), sso: aws_sdk_sso::Client::from_conf(sso) }),
      roles: RoleCache::default(),
      pending: Mutex::new(None),
      s3_config_base: base,
    }
  }
}

fn now_ms() -> i64 {
  SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn aws_err(message: impl ToString) -> AppError {
  AppError::Aws { name: "Error".into(), message: message.to_string() }
}

pub async fn s3_client(state: &AppState) -> Result<aws_sdk_s3::Client, AppError> {
  #[cfg(debug_assertions)]
  if let Some(profile) = std::env::var("S3_FINDER_DEV_PROFILE").ok().filter(|p| !p.is_empty()) {
    let cfg = aws_config::defaults(aws_config::BehaviorVersion::latest())
      .profile_name(profile)
      .region(aws_config::Region::new(CONFIG.region.clone()))
      .load()
      .await;
    return Ok(aws_sdk_s3::Client::new(&cfg));
  }
  let c = state.roles.get(state.sso.as_ref(), &token_path(), &CONFIG.sso.account_id, &CONFIG.sso.role_name).await?;
  let expiry = UNIX_EPOCH + Duration::from_millis(c.expiration_ms.max(0) as u64);
  let creds = aws_sdk_s3::config::Credentials::new(c.access_key_id, c.secret_access_key, Some(c.session_token), Some(expiry), "sso");
  let conf = aws_sdk_s3::config::Builder::from(&state.s3_config_base).credentials_provider(creds).build();
  Ok(aws_sdk_s3::Client::from_conf(conf))
}

pub async fn write_stream_to(path: &Path, mut body: impl AsyncRead + Unpin) -> Result<(), AppError> {
  let io = |e: std::io::Error| AppError::Op(format!("파일을 쓰지 못했습니다: {e}"));
  let mut file = tokio::fs::File::create(path).await.map_err(io)?;
  if let Err(e) = tokio::io::copy(&mut body, &mut file).await {
    drop(file);
    let _ = tokio::fs::remove_file(path).await;
    return Err(io(e));
  }
  Ok(())
}

pub fn preview_kind(key: &str) -> &'static str {
  let name = key.rsplit('/').next().unwrap_or("");
  let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
  match ext.as_str() {
    "jpg" | "jpeg" | "png" | "gif" | "webp" => "image",
    "txt" | "csv" | "json" | "xml" | "log" | "svg" | "html" => "text",
    _ => "other",
  }
}

async fn preview(state: &AppState, bucket: &str, key: &str) -> Result<Value, AppError> {
  let name = get_bucket(bucket)?.name.as_str();
  let client = s3_client(state).await?;
  let head = client.head_object().bucket(name).key(key).send().await?;
  let url = client.get_object().bucket(name).key(key)
    .presigned(PresigningConfig::expires_in(Duration::from_secs(URL_SECONDS)).map_err(aws_err)?)
    .await
    .map_err(aws_err)?
    .uri()
    .to_string();
  let kind = preview_kind(key);
  let text = if kind == "text" {
    let res = client.get_object().bucket(name).key(key).range(format!("bytes=0-{}", TEXT_BYTES - 1)).send().await?;
    let bytes = res.body.collect().await.map_err(aws_err)?.into_bytes();
    Some(String::from_utf8_lossy(&bytes).into_owned())
  } else {
    None
  };
  Ok(json!({
    "kind": kind, "url": url, "text": text,
    "contentType": head.content_type().unwrap_or("application/octet-stream"),
    "size": head.content_length().unwrap_or(0),
    "lastModified": head.last_modified().map(iso_millis).unwrap_or_default(),
  }))
}

async fn download(state: &AppState, bucket: &str, key: &str, path: &str) -> Result<(), AppError> {
  let name = get_bucket(bucket)?.name.as_str();
  let client = s3_client(state).await?;
  let res = client.get_object().bucket(name).key(key).send().await?;
  write_stream_to(Path::new(path), res.body.into_async_read()).await
}

async fn store(state: &AppState) -> Result<S3Store, AppError> {
  Ok(S3Store { client: s3_client(state).await? })
}

pub async fn finish_login_inner(state: &AppState) -> Value {
  let result = async {
    let p = state.pending.lock().unwrap().take().ok_or_else(|| AppError::Op("로그인을 다시 시작하세요".into()))?;
    sso::finish_login(state.sso.as_ref(), &p, &token_path(), |d| tokio::time::sleep(Duration::from_millis(d)), now_ms).await?;
    state.roles.clear().await;
    Ok(Value::Null)
  };
  respond(result.await, "로그인")
}

#[tauri::command]
pub async fn list_items(state: tauri::State<'_, AppState>, bucket: String) -> Result<Value, ()> {
  let r = async { store(&state).await?.list(&get_bucket(&bucket)?.name, "").await }.await;
  Ok(respond(r, "목록"))
}

#[tauri::command]
pub async fn get_preview(state: tauri::State<'_, AppState>, bucket: String, key: String) -> Result<Value, ()> {
  Ok(respond(preview(&state, &bucket, &key).await, &format!("미리보기 {key}")))
}

#[tauri::command]
pub async fn rename_entry(state: tauri::State<'_, AppState>, bucket: String, from: String, to: String) -> Result<Value, ()> {
  let r = async { ops::rename_entry(&store(&state).await?, get_bucket(&bucket)?, &from, &to).await }.await;
  Ok(respond(r, &format!("이름 바꾸기 {from} → {to}")))
}

#[tauri::command]
pub async fn delete_entry(state: tauri::State<'_, AppState>, bucket: String, key: String) -> Result<Value, ()> {
  let r = async { ops::delete_entry(&store(&state).await?, get_bucket(&bucket)?, &key).await }.await;
  Ok(respond(r, &format!("삭제 {key}")))
}

#[tauri::command]
pub async fn start_login(state: tauri::State<'_, AppState>) -> Result<Value, ()> {
  let r = async {
    let p = sso::start_login(state.sso.as_ref(), &CONFIG.sso.start_url, now_ms()).await?;
    let out = json!({ "userCode": p.user_code, "verificationUriComplete": p.verification_uri_complete });
    *state.pending.lock().unwrap() = Some(p);
    Ok(out)
  };
  Ok(respond(r.await, "로그인"))
}

#[tauri::command]
pub async fn finish_login(state: tauri::State<'_, AppState>) -> Result<Value, ()> {
  Ok(finish_login_inner(&state).await)
}

#[tauri::command]
pub async fn download_object(state: tauri::State<'_, AppState>, bucket: String, key: String, path: String) -> Result<Value, ()> {
  Ok(respond(download(&state, &bucket, &key, &path).await, &format!("내려받기 {key}")))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sso::{DeviceAuth, RoleCredentials};
  use std::io;
  use std::pin::Pin;
  use std::task::{Context, Poll};
  use tokio::io::ReadBuf;

  #[tokio::test]
  async fn app_state_new_does_not_panic() {
    let _ = AppState::new().await;
  }

  struct Failing(bool);
  impl AsyncRead for Failing {
    fn poll_read(mut self: Pin<&mut Self>, _: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
      if self.0 {
        return Poll::Ready(Err(io::Error::other("끊김")));
      }
      self.0 = true;
      buf.put_slice(b"abc");
      Poll::Ready(Ok(()))
    }
  }

  struct NoApi;
  #[async_trait::async_trait]
  impl SsoApi for NoApi {
    async fn register_client(&self) -> Result<(String, String), AppError> { unreachable!() }
    async fn start_device_authorization(&self, _: &str, _: &str, _: &str) -> Result<DeviceAuth, AppError> { unreachable!() }
    async fn create_token(&self, _: &PendingLogin) -> Result<(String, i64), AppError> { unreachable!() }
    async fn get_role_credentials(&self, _: &str, _: &str, _: &str) -> Result<RoleCredentials, AppError> { unreachable!() }
  }

  #[tokio::test]
  async fn failed_download_removes_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.bin");
    assert!(write_stream_to(&p, Failing(false)).await.is_err());
    assert!(!p.exists());
  }

  #[tokio::test]
  async fn download_writes_all_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.bin");
    write_stream_to(&p, &b"hello world"[..]).await.unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"hello world");
  }

  #[test]
  fn preview_kind_matches_view_ts() {
    assert_eq!(preview_kind("a/B.PNG"), "image");
    assert_eq!(preview_kind("a.json"), "text");
    assert_eq!(preview_kind("a.zip"), "other");
    assert_eq!(preview_kind("a.d/readme"), "other");
  }

  #[tokio::test]
  async fn finish_login_without_start() {
    let state = AppState {
      sso: Arc::new(NoApi),
      roles: RoleCache::default(),
      pending: Mutex::new(None),
      s3_config_base: aws_config::SdkConfig::builder().build(),
    };
    let v = finish_login_inner(&state).await;
    assert_eq!(v, json!({ "ok": false, "message": "로그인을 다시 시작하세요", "auth": false }));
  }
}
