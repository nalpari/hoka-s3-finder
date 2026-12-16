use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aws_sdk_s3::presigning::PresigningConfig;
use serde_json::{json, Value};
use tokio::io::AsyncRead;

use crate::config::{get_bucket, Bucket, CONFIG};
use crate::errors::{respond, AppError};
use crate::keys::{AccessKey, KeyStore, OsKeyStore};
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
  pub keys: Box<dyn KeyStore>,
  pub key: Mutex<Option<AccessKey>>, // 저장된 액세스 키. 있으면 SSO 대신 쓴다
  pub key_buckets: Mutex<Vec<(String, String)>>, // 키로 찾은 (버킷, 리전). 키 로그인과 key_account가 채운다
  pub dropped: Mutex<HashSet<PathBuf>>, // 이번 실행에서 사용자가 창에 끌어다 놓은 파일. 올리기는 이 경로만 읽는다 (lib.rs가 채운다)
  pub planned: Mutex<HashMap<String, (String, String)>>, // prepare_upload가 승인한 경로 → (버킷, key). upload_file은 이 짝만, 한 번씩 올린다
  pub login_gen: AtomicU64, // 키 로그인·로그아웃마다 올린다. 그 전에 시작한 SSO 대기는 늦게 승인돼도 버린다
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
      keys: Box::new(OsKeyStore),
      key: Mutex::new(OsKeyStore.load()),
      key_buckets: Mutex::new(Vec::new()),
      dropped: Mutex::default(),
      planned: Mutex::default(),
      login_gen: AtomicU64::new(0),
    }
  }
}

fn now_ms() -> i64 {
  SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn aws_err(message: impl ToString) -> AppError {
  AppError::Aws { name: "Error".into(), message: message.to_string() }
}

pub async fn s3_client(state: &AppState, account_id: &str) -> Result<aws_sdk_s3::Client, AppError> {
  #[cfg(debug_assertions)]
  if let Some(profile) = std::env::var("S3_FINDER_DEV_PROFILE").ok().filter(|p| !p.is_empty()) {
    let cfg = aws_config::defaults(aws_config::BehaviorVersion::latest())
      .profile_name(profile)
      .region(aws_config::Region::new(CONFIG.region.clone()))
      .load()
      .await;
    return Ok(aws_sdk_s3::Client::new(&cfg));
  }
  let c = state.roles.get(state.sso.as_ref(), &token_path()?, account_id, &CONFIG.sso.role_name).await?;
  let expiry = UNIX_EPOCH + Duration::from_millis(c.expiration_ms.max(0) as u64);
  let creds = aws_sdk_s3::config::Credentials::new(c.access_key_id, c.secret_access_key, Some(c.session_token), Some(expiry), "sso");
  let conf = aws_sdk_s3::config::Builder::from(&state.s3_config_base).credentials_provider(creds).build();
  Ok(aws_sdk_s3::Client::from_conf(conf))
}

fn key_client(state: &AppState, k: &AccessKey, region: &str) -> aws_sdk_s3::Client {
  let creds = aws_sdk_s3::config::Credentials::new(&k.id, &k.secret, None, None, "access-key");
  let conf = aws_sdk_s3::config::Builder::from(&state.s3_config_base)
    .region(aws_config::Region::new(region.to_string()))
    .credentials_provider(creds)
    .build();
  aws_sdk_s3::Client::from_conf(conf)
}

// 키 로그인이면 키로 찾은 버킷(쓰기는 IAM에 맡김)과 그 리전의 클라이언트, 아니면 config.json 버킷(클라이언트는 나중에 SSO로).
// 자격 증명을 쓰기 전에 버킷을 검사해서, 로그아웃 상태에서도 버킷 오류가 그대로 보이게 한다.
// 키 로그인이면 키로 만든 클라이언트, SSO면 버킷이 있는 계정(클라이언트는 쓸 때 그 계정 역할로 만든다).
#[derive(Debug)]
enum Creds {
  Key(aws_sdk_s3::Client),
  Sso(&'static str),
}

fn find_bucket(state: &AppState, name: &str) -> Result<(Bucket, Creds), AppError> {
  if let Some(k) = state.key.lock().unwrap().clone() {
    let region = state.key_buckets.lock().unwrap().iter().find(|(n, _)| n == name).map(|(_, r)| r.clone());
    let region = region.ok_or_else(|| AppError::Op(format!("알 수 없는 버킷입니다: {name}")))?;
    return Ok((Bucket { name: name.into(), writable: true }, Creds::Key(key_client(state, &k, &region))));
  }
  let (b, account) = get_bucket(name)?;
  Ok((Bucket { name: b.name.clone(), writable: b.writable }, Creds::Sso(account)))
}

async fn client_or_sso(state: &AppState, c: Creds) -> Result<aws_sdk_s3::Client, AppError> {
  match c {
    Creds::Key(c) => Ok(c),
    Creds::Sso(account) => s3_client(state, account).await,
  }
}

// 키가 볼 수 있는 (버킷, 리전). max_buckets를 넣어야 응답에 리전이 온다.
async fn list_key_buckets(client: &aws_sdk_s3::Client) -> Result<Vec<(String, String)>, AppError> {
  let buckets = client.list_buckets().max_buckets(1000).into_paginator().items().send().try_collect().await?;
  let out: Vec<_> = buckets
    .into_iter()
    .filter_map(|b| Some((b.name?, b.bucket_region.unwrap_or_else(|| CONFIG.region.clone()))))
    .collect();
  if out.is_empty() {
    return Err(AppError::Op("이 키로 볼 수 있는 버킷이 없습니다".into()));
  }
  Ok(out)
}

// 같은 폴더의 임시 파일에 받은 뒤 성공하면 덮어쓴다. 실패해도 원래 있던 파일은 그대로 남는다.
pub async fn write_stream_to(path: &Path, mut body: impl AsyncRead + Unpin) -> Result<(), AppError> {
  let io = |e: std::io::Error| AppError::Op(format!("파일을 저장하지 못했습니다: {e}"));
  let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
  let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
  let tmp = path.with_file_name(format!("{name}.{nanos}.part"));
  let mut file = tokio::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).await.map_err(io)?;
  let copied = tokio::io::copy(&mut body, &mut file).await;
  drop(file);
  let done = match copied {
    Ok(_) => {
      // 덮어쓸 때 원래 파일의 권한(맥에서 본인만 읽기 등)을 그대로 둔다.
      if let Ok(m) = tokio::fs::metadata(path).await {
        let _ = tokio::fs::set_permissions(&tmp, m.permissions()).await;
      }
      tokio::fs::rename(&tmp, path).await
    }
    Err(e) => Err(e),
  };
  if let Err(e) = done {
    let _ = tokio::fs::remove_file(&tmp).await;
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
  let (b, c) = find_bucket(state, bucket)?;
  preview_from(&client_or_sso(state, c).await?, &b.name, key).await
}

async fn preview_from(client: &aws_sdk_s3::Client, name: &str, key: &str) -> Result<Value, AppError> {
  let head = client.head_object().bucket(name).key(key).send().await?;
  let url = client.get_object().bucket(name).key(key)
    .presigned(PresigningConfig::expires_in(Duration::from_secs(URL_SECONDS)).map_err(aws_err)?)
    .await
    .map_err(aws_err)?
    .uri()
    .to_string();
  let kind = preview_kind(key);
  let text = if kind == "text" && head.content_length() == Some(0) {
    Some(String::new()) // 빈 객체에 Range를 보내면 416
  } else if kind == "text" {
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
  let (b, c) = find_bucket(state, bucket)?;
  let client = client_or_sso(state, c).await?;
  let res = client.get_object().bucket(&b.name).key(key).send().await?;
  write_stream_to(Path::new(path), res.body.into_async_read()).await
}

async fn store(state: &AppState, c: Creds) -> Result<S3Store, AppError> {
  Ok(S3Store { client: client_or_sso(state, c).await? })
}

pub async fn finish_login_inner(state: &AppState, path: &Path) -> Result<Value, AppError> {
  let started = state.login_gen.load(Ordering::SeqCst);
  let p = state.pending.lock().unwrap().take().ok_or_else(|| AppError::Op("로그인을 다시 시작하세요".into()))?;
  sso::finish_login(state.sso.as_ref(), &p, path, |d| tokio::time::sleep(Duration::from_millis(d)), now_ms).await?;
  state.roles.clear().await;
  // 기다리는 사이 키로 로그인했거나 로그아웃했으면 늦은 승인은 버린다. 아니면 저장된 키를 지운다.
  // 확인과 지우기를 키 잠금 안에서 해, 그 사이 키 로그인(같은 잠금에서 저장)이 끼어들지 못하게 한다.
  {
    let mut key = state.key.lock().unwrap();
    if state.login_gen.load(Ordering::SeqCst) == started {
      state.keys.delete()?;
      *key = None;
      state.key_buckets.lock().unwrap().clear();
      return Ok(Value::Null);
    }
  }
  sso::logout(state.sso.as_ref(), path).await?;
  Err(AppError::Op("다른 방법으로 로그인해 SSO 로그인을 취소했습니다".into()))
}

fn forget_key(state: &AppState) -> Result<(), AppError> {
  state.keys.delete()?;
  *state.key.lock().unwrap() = None;
  state.key_buckets.lock().unwrap().clear();
  Ok(())
}

// 틀린 키(ID·비밀 키)와 권한 없음은 같은 안내로 묶는다.
const KEY_REJECTED: [&str; 3] = ["InvalidAccessKeyId", "SignatureDoesNotMatch", "AccessDenied"];

// 키로 버킷 목록을 읽어 하나라도 있을 때만 저장하고, SSO 로그인은 끝낸다(한 번에 한 방식).
pub async fn key_login_inner(state: &AppState, path: &Path, key: AccessKey, client: &aws_sdk_s3::Client) -> Result<Value, AppError> {
  if key.id.is_empty() || key.secret.is_empty() {
    return Err(AppError::Op("Access Key ID와 Secret Access Key를 모두 넣으세요".into()));
  }
  let buckets = match list_key_buckets(client).await {
    Err(AppError::Aws { name, .. }) if KEY_REJECTED.contains(&name.as_str()) => {
      return Err(AppError::Op("키가 맞지 않거나 버킷 목록 권한(s3:ListAllMyBuckets)이 없습니다".into()));
    }
    r => r?,
  };
  {
    let mut k = state.key.lock().unwrap(); // finish_login_inner의 확인·지우기와 겹치지 않게
    state.login_gen.fetch_add(1, Ordering::SeqCst);
    state.keys.save(&key)?;
    *k = Some(key);
    *state.key_buckets.lock().unwrap() = buckets;
  }
  state.pending.lock().unwrap().take();
  sso::logout(state.sso.as_ref(), path).await?;
  state.roles.clear().await;
  Ok(Value::Null)
}

pub async fn logout_inner(state: &AppState, path: &Path) -> Result<Value, AppError> {
  state.login_gen.fetch_add(1, Ordering::SeqCst);
  state.pending.lock().unwrap().take();
  sso::logout(state.sso.as_ref(), path).await?;
  state.roles.clear().await;
  forget_key(state)?;
  Ok(Value::Null)
}

async fn list(state: &AppState, bucket: &str) -> Result<Vec<ops::S3Item>, AppError> {
  let (b, c) = find_bucket(state, bucket)?;
  store(state, c).await?.list(&b.name, "").await
}

async fn rename(state: &AppState, bucket: &str, from: &str, to: &str) -> Result<usize, AppError> {
  let (b, c) = find_bucket(state, bucket)?;
  ops::assert_writable(&b)?;
  ops::rename_entry(&store(state, c).await?, &b, from, to).await
}

async fn delete_many(state: &AppState, bucket: &str, keys: &[String], expected: &[String]) -> Result<usize, AppError> {
  let (b, c) = find_bucket(state, bucket)?;
  ops::assert_writable(&b)?;
  ops::delete_entries(&store(state, c).await?, &b, keys, Some(expected)).await
}

async fn new_folder(state: &AppState, bucket: &str, prefix: &str, name: &str) -> Result<String, AppError> {
  let (b, c) = find_bucket(state, bucket)?;
  ops::assert_writable(&b)?;
  ops::create_folder(&store(state, c).await?, &b, prefix, name).await
}

// 끌어다 놓은 경로의 이름과 크기. 폴더는 올리지 않는다.
async fn local_files(paths: &[String]) -> Result<Vec<(String, u64)>, AppError> {
  let mut files = Vec::new();
  for p in paths {
    let meta = tokio::fs::metadata(p).await.map_err(|e| AppError::Op(format!("파일을 읽지 못했습니다: {p} ({e})")))?;
    let name = Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !meta.is_file() {
      return Err(AppError::Op(format!("폴더는 올릴 수 없습니다. 파일만 끌어다 놓으세요: {name}")));
    }
    files.push((name, meta.len()));
  }
  Ok(files)
}

// 화면이 넘긴 경로가 실제로 끌어다 놓은 파일인지. 화면 코드가 뚫려도 다른 로컬 파일은 읽어 올리지 않는다.
fn assert_dropped(state: &AppState, paths: &[String]) -> Result<(), AppError> {
  let dropped = state.dropped.lock().unwrap();
  if let Some(p) = paths.iter().find(|p| !dropped.contains(Path::new(p))) {
    return Err(AppError::Op(format!("끌어다 놓은 파일만 올릴 수 있습니다: {p}")));
  }
  Ok(())
}

async fn prepare(state: &AppState, bucket: &str, prefix: &str, paths: &[String]) -> Result<Value, AppError> {
  let (b, c) = find_bucket(state, bucket)?;
  ops::assert_writable(&b)?;
  assert_dropped(state, paths)?;
  let files = local_files(paths).await?;
  let keys = ops::plan_upload(&store(state, c).await?, &b, prefix, &files).await?;
  let plan: Vec<Value> = paths
    .iter()
    .zip(files)
    .zip(&keys)
    .map(|((path, (name, size)), key)| json!({ "path": path, "name": name, "size": size, "key": key }))
    .collect();
  state.planned.lock().unwrap().extend(paths.iter().zip(&keys).map(|(p, k)| (p.clone(), (b.name.clone(), k.clone()))));
  Ok(json!(plan))
}

async fn upload(state: &AppState, bucket: &str, key: &str, path: &str) -> Result<(), AppError> {
  let (b, c) = find_bucket(state, bucket)?;
  ops::assert_writable(&b)?;
  // 올리기 확인(prepare)이 승인한 경로·key 짝만, 한 번만 올린다. 화면 코드가 뚫려도 다른 key나 제한을 넘는 업로드는 못 한다.
  if state.planned.lock().unwrap().remove(path) != Some((b.name.clone(), key.to_string())) {
    return Err(AppError::Op(format!("올리기 확인을 거친 파일만 올릴 수 있습니다: {path}")));
  }
  let files = local_files(&[path.to_string()]).await?;
  if files[0].1 > ops::MAX_UPLOAD_BYTES {
    return Err(AppError::Op(format!("100MB가 넘는 파일은 올릴 수 없습니다: {}", files[0].0)));
  }
  ops::upload_file(&store(state, c).await?, &b, key, Path::new(path)).await
}

#[tauri::command]
pub async fn create_folder(state: tauri::State<'_, AppState>, bucket: String, prefix: String, name: String) -> Result<Value, ()> {
  Ok(respond(new_folder(&state, &bucket, &prefix, &name).await, &format!("새 폴더 {prefix}{name}")))
}

#[tauri::command]
pub async fn prepare_upload(state: tauri::State<'_, AppState>, bucket: String, prefix: String, paths: Vec<String>) -> Result<Value, ()> {
  Ok(respond(prepare(&state, &bucket, &prefix, &paths).await, &format!("올리기 확인 {}개", paths.len())))
}

#[tauri::command]
pub async fn upload_file(state: tauri::State<'_, AppState>, bucket: String, key: String, path: String) -> Result<Value, ()> {
  Ok(respond(upload(&state, &bucket, &key, &path).await, &format!("올리기 {key}")))
}

#[tauri::command]
pub async fn list_items(state: tauri::State<'_, AppState>, bucket: String) -> Result<Value, ()> {
  Ok(respond(list(&state, &bucket).await, "목록"))
}

#[tauri::command]
pub async fn get_preview(state: tauri::State<'_, AppState>, bucket: String, key: String) -> Result<Value, ()> {
  Ok(respond(preview(&state, &bucket, &key).await, &format!("미리보기 {key}")))
}

#[tauri::command]
pub async fn rename_entry(state: tauri::State<'_, AppState>, bucket: String, from: String, to: String) -> Result<Value, ()> {
  Ok(respond(rename(&state, &bucket, &from, &to).await, &format!("이름 바꾸기 {from} → {to}")))
}

#[tauri::command]
pub async fn delete_entries(state: tauri::State<'_, AppState>, bucket: String, keys: Vec<String>, expected: Vec<String>) -> Result<Value, ()> {
  Ok(respond(delete_many(&state, &bucket, &keys, &expected).await, &format!("삭제 {}개", keys.len())))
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
  let r = async { finish_login_inner(&state, &token_path()?).await }.await;
  Ok(respond(r, "로그인"))
}

#[tauri::command]
pub async fn logout(state: tauri::State<'_, AppState>) -> Result<Value, ()> {
  let r = async { logout_inner(&state, &token_path()?).await }.await;
  Ok(respond(r, "로그아웃"))
}

#[tauri::command]
pub async fn key_login(state: tauri::State<'_, AppState>, access_key_id: String, secret_access_key: String) -> Result<Value, ()> {
  let key = AccessKey { id: access_key_id.trim().into(), secret: secret_access_key.trim().into() };
  let client = key_client(&state, &key, &CONFIG.region);
  let r = async { key_login_inner(&state, &token_path()?, key, &client).await }.await;
  Ok(respond(r, "로그인"))
}

// 목록을 읽는 사이 로그아웃하거나 다른 키로 바꿨으면 늦게 온 목록은 버린다(잠금 순서: key → key_buckets).
fn store_key_buckets(state: &AppState, k: &AccessKey, buckets: Vec<(String, String)>) {
  let current = state.key.lock().unwrap();
  if current.as_ref().is_some_and(|c| c.id == k.id) {
    *state.key_buckets.lock().unwrap() = buckets;
  }
}

// SSO면 null. 액세스 키면 ID 끝 4자리와 그 키의 버킷 목록(부를 때마다 새로 읽는다).
#[tauri::command]
pub async fn key_account(state: tauri::State<'_, AppState>) -> Result<Value, ()> {
  let key = state.key.lock().unwrap().clone();
  let r = async {
    let Some(k) = key else { return Ok(Value::Null) };
    let buckets = list_key_buckets(&key_client(&state, &k, &CONFIG.region)).await?;
    let list: Vec<Value> = buckets.iter().map(|(name, region)| json!({ "name": name, "writable": true, "region": region })).collect();
    store_key_buckets(&state, &k, buckets);
    Ok(json!({ "tail": k.tail(), "buckets": list }))
  };
  Ok(respond(r.await, "버킷 목록"))
}

#[tauri::command]
pub async fn download_object(state: tauri::State<'_, AppState>, bucket: String, key: String, path: String) -> Result<Value, ()> {
  Ok(respond(download(&state, &bucket, &key, &path).await, &format!("내려받기 {key}")))
}

// 저장 대화상자에서 고른 경로에 엑셀용 CSV를 쓴다. 다른 종류의 파일을 덮어쓰지 않게 .csv만 받는다.
// 내려받기처럼 임시 파일에 다 쓴 뒤 바꿔 넣어, 실패해도 원래 파일은 그대로 둔다.
pub async fn save_csv_to(path: &Path, contents: &str) -> Result<(), AppError> {
  if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
    return Err(AppError::Op("CSV 파일로만 저장할 수 있습니다".into()));
  }
  write_stream_to(path, contents.as_bytes()).await
}

#[tauri::command]
pub async fn save_csv(path: String, contents: String) -> Result<Value, ()> {
  Ok(respond(save_csv_to(Path::new(&path), &contents).await, "엑셀 저장"))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sso::{DeviceAuth, RoleCredentials};
  use aws_sdk_s3::operation::get_object::GetObjectOutput;
  use aws_sdk_s3::operation::head_object::HeadObjectOutput;
  use aws_sdk_s3::primitives::ByteStream;
  use aws_smithy_mocks::{mock, mock_client, RuleMode};
  use std::io;
  use std::pin::Pin;
  use std::sync::atomic::{AtomicUsize, Ordering};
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
    async fn logout(&self, _: &str) -> Result<(), AppError> { unreachable!() }
  }

  #[tokio::test]
  async fn failed_download_removes_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.bin");
    match write_stream_to(&p, Failing(false)).await {
      Err(AppError::Op(m)) => assert!(m.starts_with("파일을 저장하지 못했습니다: "), "{m}"),
      other => panic!("{other:?}"),
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
  }

  #[tokio::test]
  async fn failed_download_keeps_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.bin");
    std::fs::write(&p, b"old").unwrap();
    assert!(write_stream_to(&p, Failing(false)).await.is_err());
    assert_eq!(std::fs::read(&p).unwrap(), b"old");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
  }

  #[tokio::test]
  async fn save_csv_only_writes_csv() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("a.CSV");
    save_csv_to(&csv, "x,y").await.unwrap();
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "x,y");
    let exe = dir.path().join("a.exe");
    assert_eq!(op_msg(save_csv_to(&exe, "x").await), "CSV 파일로만 저장할 수 있습니다");
    assert!(!exe.exists());
  }

  #[tokio::test]
  async fn download_writes_all_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.bin");
    write_stream_to(&p, &b"hello world"[..]).await.unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"hello world");
  }

  #[cfg(unix)]
  #[tokio::test]
  async fn overwrite_keeps_file_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.csv");
    std::fs::write(&p, "old").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
    save_csv_to(&p, "new").await.unwrap();
    assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
  }

  #[tokio::test]
  async fn download_replaces_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.bin");
    std::fs::write(&p, b"old old old").unwrap();
    write_stream_to(&p, &b"new"[..]).await.unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"new");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
  }

  #[test]
  fn preview_kind_matches_view_ts() {
    assert_eq!(preview_kind("a/B.PNG"), "image");
    assert_eq!(preview_kind("a.json"), "text");
    assert_eq!(preview_kind("a.zip"), "other");
    assert_eq!(preview_kind("a.d/readme"), "other");
  }

  // presigned()도 mock을 거치므로 Range 없는 get_object 규칙을 따로 둔다. 돌려주는 값: (결과, Range 요청 수)
  async fn preview_of_size(size: i64) -> (Value, usize) {
    let head = mock!(aws_sdk_s3::Client::head_object).then_output(move || HeadObjectOutput::builder().content_length(size).build());
    let presign = mock!(aws_sdk_s3::Client::get_object)
      .match_requests(|r| r.range().is_none())
      .then_output(|| GetObjectOutput::builder().build());
    let ranged = mock!(aws_sdk_s3::Client::get_object)
      .match_requests(|r| r.range() == Some("bytes=0-102399"))
      .then_output(|| GetObjectOutput::builder().body(ByteStream::from_static(b"hello")).build());
    let client = mock_client!(aws_sdk_s3, RuleMode::MatchAny, [&head, &presign, &ranged]);
    (preview_from(&client, "bk", "a.txt").await.unwrap(), ranged.num_calls())
  }

  #[tokio::test]
  async fn text_preview_reads_first_100kb() {
    let (v, ranged) = preview_of_size(5).await;
    assert_eq!((v["text"].as_str(), ranged), (Some("hello"), 1));
  }

  #[tokio::test]
  async fn empty_text_preview_skips_range_get() {
    // 빈 객체에 Range를 보내면 S3는 416을 준다.
    let (v, ranged) = preview_of_size(0).await;
    assert_eq!((v["text"].as_str(), ranged), (Some(""), 0));
  }

  #[derive(Default)]
  struct MemKeys(Mutex<Option<AccessKey>>);
  impl KeyStore for MemKeys {
    fn load(&self) -> Option<AccessKey> { self.0.lock().unwrap().clone() }
    fn save(&self, k: &AccessKey) -> Result<(), AppError> { *self.0.lock().unwrap() = Some(k.clone()); Ok(()) }
    fn delete(&self) -> Result<(), AppError> { *self.0.lock().unwrap() = None; Ok(()) }
  }

  fn state(sso: Arc<dyn SsoApi>) -> AppState {
    AppState {
      sso,
      roles: RoleCache::default(),
      pending: Mutex::new(None),
      s3_config_base: aws_config::SdkConfig::builder().behavior_version(aws_config::BehaviorVersion::latest()).build(),
      keys: Box::new(MemKeys::default()),
      key: Mutex::new(None),
      key_buckets: Mutex::new(Vec::new()),
      dropped: Mutex::default(),
      planned: Mutex::default(),
      login_gen: AtomicU64::new(0),
    }
  }
  fn op_msg<T: std::fmt::Debug>(r: Result<T, AppError>) -> String {
    match r {
      Err(AppError::Op(m)) => m,
      other => panic!("{other:?}"),
    }
  }
  fn pending() -> PendingLogin {
    PendingLogin {
      client_id: "c".into(),
      client_secret: "s".into(),
      device_code: "d".into(),
      user_code: "ABCD-EFGH".into(),
      verification_uri_complete: "https://x/".into(),
      interval: 5,
      expires_at_ms: i64::MAX,
    }
  }

  // 로그인 없이(NoApi) 버킷 오류가 먼저 나와야 한다.
  #[tokio::test]
  async fn bucket_checks_come_before_login() {
    let s = state(Arc::new(NoApi));
    assert_eq!(op_msg(list(&s, "nope").await), "알 수 없는 버킷입니다: nope");
    assert_eq!(op_msg(rename(&s, "nope", "a", "b").await), "알 수 없는 버킷입니다: nope");
    assert_eq!(op_msg(rename(&s, "hoka-qd-interface-data", "a", "b").await), "읽기 전용 버킷입니다: hoka-qd-interface-data");
    assert_eq!(op_msg(delete_many(&s, "hoka-qd-interface-data", &["a".into()], &["a".into()]).await), "읽기 전용 버킷입니다: hoka-qd-interface-data");
    assert_eq!(op_msg(delete_many(&s, "nope", &["a".into()], &["a".into()]).await), "알 수 없는 버킷입니다: nope");
    let ro = "읽기 전용 버킷입니다: hoka-qd-interface-data";
    assert_eq!(op_msg(new_folder(&s, "hoka-qd-interface-data", "", "a").await), ro);
    assert_eq!(op_msg(prepare(&s, "hoka-qd-interface-data", "", &["x".into()]).await), ro);
    assert_eq!(op_msg(upload(&s, "hoka-qd-interface-data", "a", "x").await), ro);
  }

  #[tokio::test]
  async fn upload_reads_only_dropped_files() {
    let s = state(Arc::new(NoApi));
    let other = "C:/Users/me/secret.txt".to_string();
    assert!(op_msg(prepare(&s, "hoka-qd-contents", "", std::slice::from_ref(&other)).await).starts_with("끌어다 놓은 파일만"));
    // 끌어다 놓은 경로면 검사를 지나 다음 단계(파일 읽기)로 간다
    s.dropped.lock().unwrap().insert(PathBuf::from(&other));
    assert!(op_msg(prepare(&s, "hoka-qd-contents", "", std::slice::from_ref(&other)).await).starts_with("파일을 읽지 못했습니다"));
  }

  #[tokio::test]
  async fn upload_takes_only_the_planned_key_once() {
    let s = state(Arc::new(NoApi));
    let p = "C:/Users/me/a.png".to_string();
    let refused = "올리기 확인을 거친 파일만";
    s.dropped.lock().unwrap().insert(PathBuf::from(&p));
    // 끌어다 놓았어도 확인을 거치지 않았으면 거절
    assert!(op_msg(upload(&s, "hoka-qd-contents", "bo/a.png", &p).await).starts_with(refused));
    let plan = |key: &str| s.planned.lock().unwrap().insert(p.clone(), ("hoka-qd-contents".into(), key.into()));
    // 승인한 것과 다른 key면 거절
    plan("bo/a.png");
    assert!(op_msg(upload(&s, "hoka-qd-contents", "other/a.png", &p).await).starts_with(refused));
    // 짝이 맞으면 다음 단계(파일 읽기)로 가고, 승인은 한 번 쓰면 사라진다
    plan("bo/a.png");
    assert!(op_msg(upload(&s, "hoka-qd-contents", "bo/a.png", &p).await).starts_with("파일을 읽지 못했습니다"));
    assert!(op_msg(upload(&s, "hoka-qd-contents", "bo/a.png", &p).await).starts_with(refused));
  }

  #[tokio::test]
  async fn local_files_refuses_folders() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.png");
    std::fs::write(&file, b"123").unwrap();
    let f = file.to_string_lossy().into_owned();
    assert_eq!(local_files(std::slice::from_ref(&f)).await.unwrap(), [("a.png".to_string(), 3)]);
    let d = dir.path().to_string_lossy().into_owned();
    assert!(op_msg(local_files(&[f, d]).await).starts_with("폴더는 올릴 수 없습니다"));
  }

  #[tokio::test]
  async fn finish_login_without_start() {
    let v = respond(finish_login_inner(&state(Arc::new(NoApi)), Path::new("unused")).await, "로그인");
    assert_eq!(v, json!({ "ok": false, "message": "로그인을 다시 시작하세요", "auth": false }));
  }

  struct LoginApi {
    token_error: Option<&'static str>,
    role_calls: AtomicUsize,
  }
  #[async_trait::async_trait]
  impl SsoApi for LoginApi {
    async fn register_client(&self) -> Result<(String, String), AppError> { unreachable!() }
    async fn start_device_authorization(&self, _: &str, _: &str, _: &str) -> Result<DeviceAuth, AppError> { unreachable!() }
    async fn create_token(&self, _: &PendingLogin) -> Result<(String, i64), AppError> {
      match self.token_error {
        Some(name) => Err(AppError::Aws { name: name.into(), message: String::new() }),
        None => Ok(("t".into(), 28800)),
      }
    }
    async fn get_role_credentials(&self, _: &str, _: &str, _: &str) -> Result<RoleCredentials, AppError> {
      self.role_calls.fetch_add(1, Ordering::SeqCst);
      Ok(RoleCredentials { access_key_id: "a".into(), secret_access_key: "b".into(), session_token: "c".into(), expiration_ms: i64::MAX / 2 })
    }
    async fn logout(&self, _: &str) -> Result<(), AppError> { Ok(()) }
  }

  #[tokio::test]
  async fn finish_login_clears_role_cache() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sso-token.json");
    let api = Arc::new(LoginApi { token_error: None, role_calls: AtomicUsize::new(0) });
    let s = state(api.clone());
    for _ in 0..2 {
      *s.pending.lock().unwrap() = Some(pending());
      finish_login_inner(&s, &path).await.unwrap();
      s.roles.get(api.as_ref(), &path, "1", "r").await.unwrap();
    }
    assert_eq!(api.role_calls.load(Ordering::SeqCst), 2);
  }

  #[tokio::test]
  async fn logout_requires_login_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sso-token.json");
    let api = Arc::new(LoginApi { token_error: None, role_calls: AtomicUsize::new(0) });
    let s = state(api.clone());
    *s.pending.lock().unwrap() = Some(pending());
    finish_login_inner(&s, &path).await.unwrap();
    s.roles.get(api.as_ref(), &path, "1", "r").await.unwrap();
    *s.pending.lock().unwrap() = Some(pending());
    logout_inner(&s, &path).await.unwrap();
    assert!(s.pending.lock().unwrap().is_none());
    assert!(matches!(s.roles.get(api.as_ref(), &path, "1", "r").await, Err(AppError::LoginRequired)));
  }

  #[tokio::test]
  async fn failed_finish_login_clears_pending() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sso-token.json");
    let s = state(Arc::new(LoginApi { token_error: Some("AccessDeniedException"), role_calls: AtomicUsize::new(0) }));
    *s.pending.lock().unwrap() = Some(pending());
    assert_eq!(op_msg(finish_login_inner(&s, &path).await), "브라우저에서 로그인을 거부했습니다");
    assert_eq!(op_msg(finish_login_inner(&s, &path).await), "로그인을 다시 시작하세요");
  }

  fn key() -> AccessKey {
    AccessKey { id: "AKIAX1234".into(), secret: "sec".into() }
  }
  // ListBuckets 응답: 오류 코드, 또는 (버킷, 리전) 목록
  fn buckets_client(error: Option<&'static str>, buckets: &'static [(&'static str, Option<&'static str>)]) -> aws_sdk_s3::Client {
    use aws_sdk_s3::error::ErrorMetadata;
    use aws_sdk_s3::operation::list_buckets::{ListBucketsError, ListBucketsOutput};
    let rule = match error {
      Some(code) => mock!(aws_sdk_s3::Client::list_buckets).then_error(move || ListBucketsError::generic(ErrorMetadata::builder().code(code).build())),
      None => mock!(aws_sdk_s3::Client::list_buckets).then_output(move || {
        let list = buckets.iter().map(|(n, r)| aws_sdk_s3::types::Bucket::builder().name(*n).set_bucket_region(r.map(String::from)).build());
        ListBucketsOutput::builder().set_buckets(Some(list.collect())).build()
      }),
    };
    mock_client!(aws_sdk_s3, [&rule])
  }
  fn list_client(error: Option<&'static str>) -> aws_sdk_s3::Client {
    buckets_client(error, &[("their-bucket", Some("us-east-1"))])
  }
  // SSO로 로그인해 토큰 파일을 만든 상태
  async fn sso_logged_in(path: &Path) -> AppState {
    let s = state(Arc::new(LoginApi { token_error: None, role_calls: AtomicUsize::new(0) }));
    *s.pending.lock().unwrap() = Some(pending());
    finish_login_inner(&s, path).await.unwrap();
    s
  }

  #[tokio::test]
  async fn key_login_saves_key_and_ends_sso() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sso-token.json");
    let s = sso_logged_in(&path).await;
    key_login_inner(&s, &path, key(), &list_client(None)).await.unwrap();
    assert_eq!(s.keys.load().map(|k| k.id), Some("AKIAX1234".into()));
    assert!(s.key.lock().unwrap().is_some());
    assert!(!path.exists());
  }

  #[tokio::test]
  async fn rejected_key_is_not_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sso-token.json");
    let s = sso_logged_in(&path).await;
    for code in KEY_REJECTED {
      let r = key_login_inner(&s, &path, key(), &list_client(Some(code))).await;
      assert_eq!(op_msg(r), "키가 맞지 않거나 버킷 목록 권한(s3:ListAllMyBuckets)이 없습니다");
    }
    let r = key_login_inner(&s, &path, key(), &buckets_client(None, &[])).await;
    assert_eq!(op_msg(r), "이 키로 볼 수 있는 버킷이 없습니다");
    assert!(s.keys.load().is_none());
    assert!(path.exists());
  }

  // 키 로그인 뒤에는 config.json이 아니라 키로 찾은 버킷만 쓰고, 쓰기는 IAM에 맡긴다.
  #[tokio::test]
  async fn key_mode_uses_key_buckets() {
    let dir = tempfile::tempdir().unwrap();
    let s = state(Arc::new(NoApi));
    key_login_inner(&s, &dir.path().join("sso-token.json"), key(), &buckets_client(None, &[("a", Some("us-west-2")), ("b", None)])).await.unwrap();
    assert_eq!(*s.key_buckets.lock().unwrap(), [("a".into(), "us-west-2".into()), ("b".into(), CONFIG.region.clone())]);
    let (b, c) = find_bucket(&s, "a").unwrap();
    assert!(b.writable);
    let Creds::Key(c) = c else { panic!("키 클라이언트가 아님") };
    assert_eq!(c.config().region().map(|r| r.as_ref()), Some("us-west-2"));
    assert_eq!(op_msg(find_bucket(&s, "hoka-qd-contents")), "알 수 없는 버킷입니다: hoka-qd-contents");
  }

  // SSO면 버킷 이름으로 계정을 찾는다(PRD 버킷은 PRD 계정).
  #[test]
  fn sso_bucket_uses_its_account() {
    let s = state(Arc::new(NoApi));
    let (b, c) = find_bucket(&s, "hoka-prd-contents").unwrap();
    assert!(b.writable);
    assert!(matches!(c, Creds::Sso("520183116823")));
    assert!(matches!(find_bucket(&s, "hoka-qd-contents").unwrap().1, Creds::Sso("874927897637")));
  }

  #[test]
  fn stale_key_buckets_are_dropped() {
    let s = state(Arc::new(NoApi));
    *s.key.lock().unwrap() = Some(AccessKey { id: "AKIANEW".into(), secret: "x".into() });
    store_key_buckets(&s, &key(), vec![("old".into(), "r".into())]);
    assert!(s.key_buckets.lock().unwrap().is_empty());
    store_key_buckets(&s, &AccessKey { id: "AKIANEW".into(), secret: "x".into() }, vec![("new".into(), "r".into())]);
    assert_eq!(s.key_buckets.lock().unwrap()[0].0, "new");
  }

  #[tokio::test]
  async fn empty_key_is_refused() {
    let s = state(Arc::new(NoApi));
    let r = key_login_inner(&s, Path::new("unused"), AccessKey { id: "a".into(), secret: String::new() }, &list_client(None)).await;
    assert_eq!(op_msg(r), "Access Key ID와 Secret Access Key를 모두 넣으세요");
  }

  #[tokio::test]
  async fn sso_login_and_logout_forget_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sso-token.json");
    let s = sso_logged_in(&path).await;
    key_login_inner(&s, &path, key(), &list_client(None)).await.unwrap();
    *s.pending.lock().unwrap() = Some(pending());
    finish_login_inner(&s, &path).await.unwrap();
    assert!(s.keys.load().is_none() && s.key.lock().unwrap().is_none());

    key_login_inner(&s, &path, key(), &list_client(None)).await.unwrap();
    logout_inner(&s, &path).await.unwrap();
    assert!(s.keys.load().is_none() && s.key.lock().unwrap().is_none());
  }

  // 브라우저 승인을 기다리는 사이 키로 로그인하면, 늦게 온 SSO 승인이 그 키를 지우지 않는다.
  struct GateApi(tokio::sync::Notify);
  #[async_trait::async_trait]
  impl SsoApi for GateApi {
    async fn register_client(&self) -> Result<(String, String), AppError> { unreachable!() }
    async fn start_device_authorization(&self, _: &str, _: &str, _: &str) -> Result<DeviceAuth, AppError> { unreachable!() }
    async fn create_token(&self, _: &PendingLogin) -> Result<(String, i64), AppError> {
      self.0.notified().await;
      Ok(("t".into(), 28800))
    }
    async fn get_role_credentials(&self, _: &str, _: &str, _: &str) -> Result<RoleCredentials, AppError> { unreachable!() }
    async fn logout(&self, _: &str) -> Result<(), AppError> { Ok(()) }
  }

  #[tokio::test]
  async fn late_sso_approval_keeps_new_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sso-token.json");
    let api = Arc::new(GateApi(tokio::sync::Notify::new()));
    let s = state(api.clone());
    *s.pending.lock().unwrap() = Some(pending());
    let (late, _) = tokio::join!(finish_login_inner(&s, &path), async {
      key_login_inner(&s, &path, key(), &list_client(None)).await.unwrap();
      api.0.notify_one();
    });
    assert_eq!(op_msg(late), "다른 방법으로 로그인해 SSO 로그인을 취소했습니다");
    assert_eq!(s.keys.load().map(|k| k.id), Some("AKIAX1234".into()));
    assert!(!path.exists());
  }
}
