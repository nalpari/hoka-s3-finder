use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use async_trait::async_trait;
use futures_util::{stream, StreamExt, TryStreamExt};
use serde::Serialize;

use crate::config::Bucket;
use crate::errors::AppError;

pub const MAX_FOLDER_OBJECTS: usize = 1000;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct S3Item {
  pub key: String,
  pub size: i64,
  pub last_modified: String, // ISO 문자열
}

#[async_trait]
pub trait Store: Send + Sync {
  /// 접두어 아래 전부(페이지 끝까지)
  async fn list(&self, bucket: &str, prefix: &str) -> Result<Vec<S3Item>, AppError>;
  async fn exists(&self, bucket: &str, key: &str) -> Result<bool, AppError>;
  async fn copy(&self, bucket: &str, from: &str, to: &str) -> Result<(), AppError>;
  /// 하나라도 실패하면 AppError::Remove
  async fn remove(&self, bucket: &str, keys: &[String]) -> Result<(), AppError>;
  /// file이 None이면 0바이트(폴더 표식)
  async fn put(&self, bucket: &str, key: &str, file: Option<&Path>, content_type: &str) -> Result<(), AppError>;
}

fn op<T>(message: String) -> Result<T, AppError> {
  Err(AppError::Op(message))
}

fn is_folder(key: &str) -> bool {
  key.ends_with('/')
}

// TS의 reason(e): 오류를 메시지 문장으로.
fn reason(e: &AppError) -> String {
  match e {
    AppError::Op(m) => m.clone(),
    AppError::Aws { message, .. } => message.clone(),
    AppError::Remove { keys, code } => format!("{}개를 지우지 못했습니다 ({code}): {}", keys.len(), keys.join(", ")),
    AppError::LoginRequired => "AWS 로그인이 없거나 만료됐습니다. 로그인을 누르세요".to_string(),
  }
}

pub fn assert_writable(bucket: &Bucket) -> Result<(), AppError> {
  if !bucket.writable {
    return op(format!("읽기 전용 버킷입니다: {}", bucket.name));
  }
  Ok(())
}

async fn folder_items(store: &dyn Store, bucket: &Bucket, prefix: &str) -> Result<Vec<S3Item>, AppError> {
  let items = store.list(&bucket.name, prefix).await?;
  if items.is_empty() {
    return op(format!("비어 있거나 없는 폴더입니다: {prefix}"));
  }
  if items.len() > MAX_FOLDER_OBJECTS {
    return op(format!("폴더 안 객체가 1,000개를 넘습니다 ({}개): {prefix}", items.len()));
  }
  Ok(items)
}

// 순서가 안전장치다: 검사 → 전부 복사 → 원본 삭제.
pub async fn rename_entry(store: &dyn Store, bucket: &Bucket, from: &str, to: &str) -> Result<usize, AppError> {
  assert_writable(bucket)?;
  if to.is_empty() || to.starts_with('/') {
    return op(format!("잘못된 대상 key입니다: {to}"));
  }
  if to == from {
    return op("바뀐 이름이 없습니다".into());
  }
  if is_folder(from) != is_folder(to) {
    return op("파일과 폴더는 서로 바꿀 수 없습니다 (끝의 / 확인)".into());
  }
  if is_folder(from) && to.starts_with(from) {
    return op(format!("폴더를 자기 안으로 옮길 수 없습니다: {from} → {to}"));
  }

  let pairs: Vec<(String, String)> = if is_folder(from) {
    let sources = folder_items(store, bucket, from).await?;
    let pairs: Vec<(String, String)> =
      sources.iter().map(|i| (i.key.clone(), format!("{to}{}", &i.key[from.len()..]))).collect();
    let existing: HashSet<String> = store.list(&bucket.name, to).await?.into_iter().map(|i| i.key).collect();
    if let Some((_, t)) = pairs.iter().find(|(_, t)| existing.contains(t)) {
      return op(format!("이미 있는 key입니다: {t}"));
    }
    pairs
  } else {
    if !store.exists(&bucket.name, from).await? {
      return op(format!("없는 key입니다: {from}"));
    }
    if store.exists(&bucket.name, to).await? {
      return op(format!("이미 있는 key입니다: {to}"));
    }
    vec![(from.to_string(), to.to_string())]
  };

  // shortcut: 순차 복사라 1,000개면 수십 초, 느리면 동시 실행 수를 제한해 병렬화
  let mut made: Vec<String> = Vec::new();
  for (source, target) in &pairs {
    if let Err(e) = store.copy(&bucket.name, source, target).await {
      if !made.is_empty() && let Err(cleanup) = store.remove(&bucket.name, &made).await {
        return op(format!("복사 실패: {source} ({}). 복사본 정리에도 실패했습니다: {}", reason(&e), reason(&cleanup)));
      }
      return op(format!("복사 실패: {source} ({}). 만든 복사본 {}개를 지웠고 원본은 그대로입니다", reason(&e), made.len()));
    }
    made.push(target.clone());
  }

  // 원본 삭제가 실패해도 복사본은 지우지 않는다. 새 위치는 이미 완전하다.
  let sources: Vec<String> = pairs.iter().map(|(s, _)| s.clone()).collect();
  if let Err(e) = store.remove(&bucket.name, &sources).await {
    let (count, detail) = match &e {
      AppError::Remove { keys, .. } => (format!("{}개를", keys.len()), keys.join(", ")),
      other => ("일부를".to_string(), reason(other)),
    };
    return op(format!(
      "이름 바꾸기는 끝났지만 원본 {count} 지우지 못했습니다. 원래 위치 {from}을 삭제해 정리하세요: {detail}"
    ));
  }
  Ok(pairs.len())
}

#[cfg(test)] // 단일 삭제도 화면이 확인한 목록(expected)을 넘기는 delete_entries를 쓴다
pub async fn delete_entry(store: &dyn Store, bucket: &Bucket, key: &str) -> Result<usize, AppError> {
  delete_entries(store, bucket, &[key.to_string()], None).await
}

// 고른 항목(파일·폴더)을 모두 먼저 검사해 하나라도 문제면 아무것도 지우지 않고, 통과하면 한 번에 지운다.
// expected는 사용자가 확인한 객체 key 전부(폴더 표식 포함)다. 다시 조회한 결과와 하나라도 다르면
// (확인 뒤 다른 사람이 올리거나 지운 경우, 개수가 같아도) 지우지 않는다.
pub async fn delete_entries(store: &dyn Store, bucket: &Bucket, keys: &[String], expected: Option<&[String]>) -> Result<usize, AppError> {
  assert_writable(bucket)?;
  if keys.is_empty() {
    return op("지울 항목을 고르세요".into());
  }
  let (folders, files): (Vec<&String>, Vec<&String>) = keys.iter().partition(|k| is_folder(k));
  // 요청 한 번(DeleteObjects 1,000개)으로 끝내야 중간에 일부만 지워진 채 멈추지 않는다.
  // 한도는 넘는 즉시 확인해 남은 폴더 조회·파일 확인 요청을 보내지 않는다.
  let over = |n: usize| op(format!("한 번에 지울 수 있는 객체는 1,000개까지입니다 ({n}개 이상). 나눠서 지우세요"));
  let mut all: BTreeSet<String> = files.iter().map(|k| k.to_string()).collect();
  if all.len() > MAX_FOLDER_OBJECTS {
    return over(all.len());
  }
  for key in folders {
    all.extend(folder_items(store, bucket, key).await?.into_iter().map(|i| i.key));
    if all.len() > MAX_FOLDER_OBJECTS {
      return over(all.len());
    }
  }
  if let Some(expected) = expected {
    let expected: BTreeSet<&str> = expected.iter().map(String::as_str).collect();
    if !all.iter().map(String::as_str).eq(expected.iter().copied()) {
      return op(format!(
        "확인한 뒤 목록이 바뀌어 아무것도 지우지 않았습니다 (확인 {}개, 지금 {}개). 새로고침한 뒤 다시 고르세요",
        expected.len(),
        all.len()
      ));
    }
  }
  // 파일 1,000개를 하나씩 확인하면 수십 초가 걸려 동시에 보낸다.
  // 스트림 안 클로저로 만들면 Send 수명 추론이 실패해 먼저 모아 둔다. 실제 요청은 buffered가 16개씩 보낸다.
  let checks: Vec<_> = files.iter().map(|k| store.exists(&bucket.name, k)).collect();
  let found: Vec<bool> = stream::iter(checks).buffered(16).try_collect().await?;
  if let Some((key, _)) = files.iter().zip(&found).find(|(_, ok)| !**ok) {
    return op(format!("없는 key입니다: {key}"));
  }
  let all: Vec<String> = all.into_iter().collect();
  store.remove(&bucket.name, &all).await?;
  Ok(all.len())
}

fn check_prefix(prefix: &str) -> Result<(), AppError> {
  if prefix.starts_with('/') || !(prefix.is_empty() || is_folder(prefix)) {
    return op(format!("잘못된 폴더 경로입니다: {prefix}"));
  }
  Ok(())
}

// 폴더·파일 이름 한 조각. 경로를 바꿔 버리는 '/'와 '.'·'..'는 받지 않는다.
fn check_name(name: &str) -> Result<(), AppError> {
  if name.is_empty() || name.contains('/') || name == "." || name == ".." {
    return op(format!("쓸 수 없는 이름입니다: '{name}' (비어 있거나 / 가 들어 있음)"));
  }
  Ok(())
}

// prefix 아래에 빈 폴더 표식(name/)을 만든다. 같은 이름의 폴더나 파일이 있으면 만들지 않는다.
pub async fn create_folder(store: &dyn Store, bucket: &Bucket, prefix: &str, name: &str) -> Result<String, AppError> {
  assert_writable(bucket)?;
  check_prefix(prefix)?;
  let name = name.trim();
  check_name(name)?;
  let key = format!("{prefix}{name}/");
  if !store.list(&bucket.name, &key).await?.is_empty() || store.exists(&bucket.name, &key[..key.len() - 1]).await? {
    return op(format!("이미 있는 이름입니다: {prefix}{name}"));
  }
  store.put(&bucket.name, &key, None, "application/x-directory").await?;
  Ok(key)
}

pub const MAX_UPLOAD_FILES: usize = 5;
pub const MAX_UPLOAD_BYTES: u64 = 100 * 1024 * 1024;

// 끌어다 놓은 파일(이름, 크기)을 prefix에 올려도 되는지 모두 먼저 검사하고 올라갈 key를 돌려준다.
// 하나라도 걸리면 아무것도 올리지 않는다. 같은 이름은 덮어쓰지 않는다(버전 관리가 꺼져 있어 되돌릴 수 없다).
pub async fn plan_upload(store: &dyn Store, bucket: &Bucket, prefix: &str, files: &[(String, u64)]) -> Result<Vec<String>, AppError> {
  assert_writable(bucket)?;
  check_prefix(prefix)?;
  let total: u64 = files.iter().map(|(_, size)| size).sum();
  if files.is_empty() || files.len() > MAX_UPLOAD_FILES || total > MAX_UPLOAD_BYTES {
    return op(format!(
      "한 번에 5개, 합계 100MB까지 올릴 수 있습니다 (지금 {}개, {:.1}MB)",
      files.len(),
      total as f64 / 1024.0 / 1024.0
    ));
  }
  let mut keys = Vec::new();
  for (name, _) in files {
    check_name(name)?;
    let key = format!("{prefix}{name}");
    if keys.contains(&key) {
      return op(format!("이름이 같은 파일을 함께 올릴 수 없습니다: {name}"));
    }
    keys.push(key);
  }
  let checks: Vec<_> = keys.iter().map(|k| store.exists(&bucket.name, k)).collect();
  let found: Vec<bool> = stream::iter(checks).buffered(MAX_UPLOAD_FILES).try_collect().await?;
  let taken: Vec<&str> = keys.iter().zip(&found).filter(|(_, hit)| **hit).map(|(k, _)| k.as_str()).collect();
  if !taken.is_empty() {
    return op(format!("같은 이름의 파일이 이미 있어 아무것도 올리지 않았습니다: {}", taken.join(", ")));
  }
  Ok(keys)
}

// 파일 하나를 올린다. 검사와 업로드 사이에 누가 같은 key를 만들었을 수 있어 올리기 직전에 다시 확인한다.
pub async fn upload_file(store: &dyn Store, bucket: &Bucket, key: &str, file: &Path) -> Result<(), AppError> {
  assert_writable(bucket)?;
  if store.exists(&bucket.name, key).await? {
    return op(format!("같은 이름의 파일이 이미 있습니다: {key}"));
  }
  store.put(&bucket.name, key, Some(file), content_type(key)).await
}

// 공개 URL로 열 때 브라우저가 내려받지 않고 바로 보여 주도록 확장자로 형식을 붙인다.
pub fn content_type(key: &str) -> &'static str {
  let ext = key.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
  match ext.as_str() {
    "png" => "image/png",
    "jpg" | "jpeg" => "image/jpeg",
    "gif" => "image/gif",
    "webp" => "image/webp",
    "svg" => "image/svg+xml",
    "avif" => "image/avif",
    "ico" => "image/x-icon",
    "pdf" => "application/pdf",
    "json" => "application/json",
    "txt" | "log" => "text/plain; charset=utf-8",
    "csv" => "text/csv; charset=utf-8",
    // html·js는 일부러 뺀다. 공개 도메인에서 페이지로 실행되지 않고 내려받아지게 둔다.
    "css" => "text/css; charset=utf-8",
    "xml" => "application/xml",
    "mp4" => "video/mp4",
    "webm" => "video/webm",
    "mov" => "video/quicktime",
    "mp3" => "audio/mpeg",
    "zip" => "application/zip",
    _ => "application/octet-stream",
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::collections::BTreeMap;
  use std::sync::Mutex;

  fn contents() -> Bucket {
    Bucket { name: "hoka-qd-contents".into(), writable: true }
  }
  fn readonly() -> Bucket {
    Bucket { name: "hoka-qd-interface-data".into(), writable: false }
  }

  #[derive(Default)]
  struct Fake {
    items: Mutex<BTreeMap<String, S3Item>>,
    calls: Mutex<Vec<String>>,
    fail_copy_on: Option<String>,
    fail_remove_on: Option<String>,
  }

  fn fake(keys: &[&str]) -> Fake {
    let f = Fake::default();
    for k in keys {
      f.items.lock().unwrap().insert(k.to_string(), S3Item { key: k.to_string(), size: 1, last_modified: "2026-12-01T00:00:00.000Z".into() });
    }
    f
  }
  fn numbered(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("a/{i}")).collect()
  }
  fn fake_owned(keys: &[String]) -> Fake {
    fake(&keys.iter().map(String::as_str).collect::<Vec<_>>())
  }

  impl Fake {
    fn keys(&self) -> Vec<String> {
      self.items.lock().unwrap().keys().cloned().collect()
    }
    fn calls(&self) -> Vec<String> {
      self.calls.lock().unwrap().clone()
    }
    fn log(&self, s: String) {
      self.calls.lock().unwrap().push(s);
    }
  }

  #[async_trait]
  impl Store for Fake {
    async fn list(&self, _b: &str, prefix: &str) -> Result<Vec<S3Item>, AppError> {
      self.log(format!("list {prefix}"));
      Ok(self.items.lock().unwrap().values().filter(|i| i.key.starts_with(prefix)).cloned().collect())
    }
    async fn exists(&self, _b: &str, key: &str) -> Result<bool, AppError> {
      self.log(format!("exists {key}"));
      Ok(self.items.lock().unwrap().contains_key(key))
    }
    async fn copy(&self, _b: &str, from: &str, to: &str) -> Result<(), AppError> {
      self.log(format!("copy {from} {to}"));
      if self.fail_copy_on.as_deref() == Some(from) {
        return Err(AppError::Op(format!("copy failed: {from}")));
      }
      let mut items = self.items.lock().unwrap();
      let Some(src) = items.get(from).cloned() else {
        return Err(AppError::Op(format!("no such key: {from}")));
      };
      items.insert(to.to_string(), S3Item { key: to.to_string(), ..src });
      Ok(())
    }
    async fn remove(&self, _b: &str, keys: &[String]) -> Result<(), AppError> {
      self.log(format!("remove {}", keys.join(",")));
      let mut failed = Vec::new();
      let mut items = self.items.lock().unwrap();
      for k in keys {
        if self.fail_remove_on.as_deref() == Some(k.as_str()) {
          failed.push(k.clone());
        } else {
          items.remove(k);
        }
      }
      if failed.is_empty() { Ok(()) } else { Err(AppError::Remove { keys: failed, code: "AccessDenied".into() }) }
    }
    async fn put(&self, _b: &str, key: &str, file: Option<&Path>, content_type: &str) -> Result<(), AppError> {
      self.log(format!("put {key} {content_type}"));
      let size = file.map_or(0, |p| std::fs::metadata(p).unwrap().len() as i64);
      self.items.lock().unwrap().insert(key.to_string(), S3Item { key: key.to_string(), size, last_modified: String::new() });
      Ok(())
    }
  }

  fn is_op<T: std::fmt::Debug>(r: Result<T, AppError>) -> bool {
    matches!(r, Err(AppError::Op(_)))
  }

  #[tokio::test]
  async fn file_rename_copies_then_removes_source() {
    let s = fake(&["a/x.png"]);
    assert_eq!(rename_entry(&s, &contents(), "a/x.png", "b/y.png").await.unwrap(), 1);
    assert_eq!(s.keys(), ["b/y.png"]);
  }
  #[tokio::test]
  async fn folder_rename_copies_all_before_removing_source() {
    let s = fake(&["a/1", "a/2", "a/c/3"]);
    assert_eq!(rename_entry(&s, &contents(), "a/", "z/").await.unwrap(), 3);
    assert_eq!(s.keys(), ["z/1", "z/2", "z/c/3"]);
    let calls = s.calls();
    let first_remove = calls.iter().position(|c| c.starts_with("remove")).unwrap();
    assert_eq!(calls[..first_remove].iter().filter(|c| c.starts_with("copy")).count(), 3);
  }
  #[tokio::test]
  async fn copy_failure_removes_only_made_copies() {
    let mut s = fake(&["a/1", "a/2", "a/3"]);
    s.fail_copy_on = Some("a/3".into());
    assert!(is_op(rename_entry(&s, &contents(), "a/", "z/").await));
    assert_eq!(s.keys(), ["a/1", "a/2", "a/3"]);
  }
  #[tokio::test]
  async fn copy_failure_message_counts_removed_copies() {
    let mut s = fake(&["a/1", "a/2", "a/3"]);
    s.fail_copy_on = Some("a/3".into());
    match rename_entry(&s, &contents(), "a/", "z/").await {
      Err(AppError::Op(m)) => assert_eq!(m, "복사 실패: a/3 (copy failed: a/3). 만든 복사본 2개를 지웠고 원본은 그대로입니다"),
      other => panic!("{other:?}"),
    }
  }
  #[tokio::test]
  async fn copy_failure_with_failed_cleanup_says_so() {
    let mut s = fake(&["a/1", "a/2", "a/3"]);
    s.fail_copy_on = Some("a/3".into());
    s.fail_remove_on = Some("z/1".into());
    match rename_entry(&s, &contents(), "a/", "z/").await {
      Err(AppError::Op(m)) => assert!(m.contains("복사본 정리에도 실패했습니다"), "{m}"),
      other => panic!("{other:?}"),
    }
  }
  #[tokio::test]
  async fn existing_target_rejected_for_file() {
    let s = fake(&["a/x", "b/x"]);
    assert!(is_op(rename_entry(&s, &contents(), "a/x", "b/x").await));
    assert_eq!(s.keys(), ["a/x", "b/x"]);
  }
  #[tokio::test]
  async fn any_clash_in_target_folder_rejected() {
    let s = fake(&["a/1", "a/2", "z/2"]);
    assert!(is_op(rename_entry(&s, &contents(), "a/", "z/").await));
    assert_eq!(s.calls().iter().filter(|c| c.starts_with("copy")).count(), 0);
  }
  #[tokio::test]
  async fn folder_into_itself_rejected() {
    assert!(is_op(rename_entry(&fake(&["a/1"]), &contents(), "a/", "a/b/").await));
  }
  #[tokio::test]
  async fn invalid_targets_rejected() {
    for (from, to) in [("a/x", "a/x"), ("a/x", ""), ("a/x", "/b"), ("a/x", "b/"), ("a/", "b")] {
      assert!(is_op(rename_entry(&fake(&["a/x"]), &contents(), from, to).await), "{from} -> {to}");
    }
  }
  #[tokio::test]
  async fn folders_over_1000_rejected_for_rename_and_delete() {
    let keys = numbered(1001);
    assert!(is_op(rename_entry(&fake_owned(&keys), &contents(), "a/", "z/").await));
    assert!(is_op(delete_entry(&fake_owned(&keys), &contents(), "a/").await));
  }
  #[tokio::test]
  async fn folder_of_1000_allowed() {
    assert_eq!(delete_entry(&fake_owned(&numbered(1000)), &contents(), "a/").await.unwrap(), 1000);
  }
  #[tokio::test]
  async fn readonly_bucket_never_touches_store() {
    let s = fake(&["a/x"]);
    assert!(is_op(rename_entry(&s, &readonly(), "a/x", "b/x").await));
    assert!(is_op(delete_entry(&s, &readonly(), "a/x").await));
    assert!(s.calls().is_empty());
  }
  #[tokio::test]
  async fn folder_delete_only_under_prefix() {
    let s = fake(&["a/1", "a/2", "ab/3"]);
    assert_eq!(delete_entry(&s, &contents(), "a/").await.unwrap(), 2);
    assert_eq!(s.keys(), ["ab/3"]);
  }
  #[tokio::test]
  async fn missing_file_or_empty_folder_delete_is_op_error() {
    assert!(is_op(delete_entry(&fake(&[]), &contents(), "a/x").await));
    assert!(is_op(delete_entry(&fake(&[]), &contents(), "a/").await));
  }
  #[tokio::test]
  async fn partial_source_delete_failure_keeps_copies_and_reports_remaining() {
    let mut s = fake(&["a/1", "a/2"]);
    s.fail_remove_on = Some("a/2".into());
    match rename_entry(&s, &contents(), "a/", "z/").await {
      Err(AppError::Op(m)) => {
        assert!(m.contains("원본 1개를 지우지 못했습니다"), "{m}");
        assert!(m.contains("a/2"), "{m}");
      }
      other => panic!("{other:?}"),
    }
    assert_eq!(s.keys(), ["a/2", "z/1", "z/2"]);
  }
  #[tokio::test]
  async fn delete_entries_removes_files_and_folders_together() {
    let s = fake(&["a/1", "a/2", "b", "c", "d"]);
    let keys = ["a/".to_string(), "b".to_string(), "c".to_string()];
    assert_eq!(delete_entries(&s, &contents(), &keys, None).await.unwrap(), 4);
    assert_eq!(s.keys(), ["d"]);
  }
  fn strings(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| k.to_string()).collect()
  }
  #[tokio::test]
  async fn delete_entries_with_matching_expected_removes_including_marker() {
    let s = fake(&["a/", "a/1", "b", "c"]);
    let expected = strings(&["b", "a/1", "a/"]);
    assert_eq!(delete_entries(&s, &contents(), &strings(&["a/", "b"]), Some(&expected)).await.unwrap(), 3);
    assert_eq!(s.keys(), ["c"]);
  }
  #[tokio::test]
  async fn delete_entries_rejects_objects_added_after_confirm() {
    let s = fake(&["a/1", "a/2", "a/new"]);
    let expected = strings(&["a/1", "a/2"]);
    assert!(is_op(delete_entries(&s, &contents(), &strings(&["a/"]), Some(&expected)).await));
    assert_eq!(s.keys(), ["a/1", "a/2", "a/new"]);
    assert!(!s.calls().iter().any(|c| c.starts_with("remove")), "{:?}", s.calls());
  }
  #[tokio::test]
  async fn delete_entries_rejects_same_count_but_different_keys() {
    let s = fake(&["a/1", "a/new"]);
    let expected = strings(&["a/1", "a/2"]);
    assert!(is_op(delete_entries(&s, &contents(), &strings(&["a/"]), Some(&expected)).await));
    assert_eq!(s.keys(), ["a/1", "a/new"]);
  }
  #[tokio::test]
  async fn delete_entries_rejects_marker_missing_from_expected() {
    let s = fake(&["a/", "a/1"]);
    assert!(is_op(delete_entries(&s, &contents(), &strings(&["a/"]), Some(&strings(&["a/1"]))).await));
    assert_eq!(s.keys(), ["a/", "a/1"]);
  }
  #[tokio::test]
  async fn delete_entries_checks_all_before_removing_any() {
    let s = fake(&["a/1", "b"]);
    let keys = ["a/".to_string(), "b".to_string(), "missing".to_string()];
    assert!(is_op(delete_entries(&s, &contents(), &keys, None).await));
    assert_eq!(s.keys(), ["a/1", "b"]);
    assert!(!s.calls().iter().any(|c| c.starts_with("remove")), "{:?}", s.calls());
  }
  #[tokio::test]
  async fn delete_entries_rejects_over_1000_objects_in_total() {
    let mut keys: Vec<String> = (0..600).map(|i| format!("a/{i}")).collect();
    keys.extend((0..401).map(|i| format!("f{i}")));
    let all: Vec<&str> = keys.iter().map(String::as_str).collect();
    let s = fake(&all);
    let picked: Vec<String> = std::iter::once("a/".to_string()).chain(keys[600..].iter().cloned()).collect();
    assert!(is_op(delete_entries(&s, &contents(), &picked, None).await));
    // 한도를 넘으면 파일 존재 확인도 보내지 않는다.
    assert!(!s.calls().iter().any(|c| c.starts_with("remove") || c.starts_with("exists")), "{:?}", s.calls());
    assert_eq!(delete_entries(&s, &contents(), &picked[..401], None).await.unwrap(), 1000);
  }
  #[tokio::test]
  async fn delete_entries_rejects_empty_and_readonly() {
    let s = fake(&["a"]);
    assert!(is_op(delete_entries(&s, &contents(), &[], None).await));
    assert!(is_op(delete_entries(&s, &readonly(), &["a".to_string()], None).await));
    assert!(s.calls().is_empty());
  }
  #[tokio::test]
  async fn folder_marker_objects_move_and_delete_and_count() {
    let s = fake(&["a/", "a/1"]);
    assert_eq!(rename_entry(&s, &contents(), "a/", "z/").await.unwrap(), 2);
    assert_eq!(s.keys(), ["z/", "z/1"]);
    assert_eq!(delete_entry(&s, &contents(), "z/").await.unwrap(), 2);
    assert!(s.keys().is_empty());
  }

  #[tokio::test]
  async fn create_folder_makes_marker_and_refuses_taken_or_bad_names() {
    let s = fake(&["a/x/1", "a/f"]);
    assert_eq!(create_folder(&s, &contents(), "a/", "  새 폴더 ").await.unwrap(), "a/새 폴더/");
    assert!(s.keys().contains(&"a/새 폴더/".to_string()));
    for name in ["x", "f", "", "b/c", ".."] {
      assert!(is_op(create_folder(&s, &contents(), "a/", name).await), "{name}");
    }
    assert!(is_op(create_folder(&s, &contents(), "a", "y").await));
    let r = fake(&[]);
    assert!(is_op(create_folder(&r, &readonly(), "", "y").await));
    assert!(r.calls().is_empty());
  }

  #[tokio::test]
  async fn plan_upload_checks_limits_names_and_existing_before_anything() {
    let s = fake(&["bo/taken.png"]);
    let f = |n: &str, size: u64| (n.to_string(), size);
    assert_eq!(plan_upload(&s, &contents(), "bo/", &[f("a.png", 1), f("b.txt", 2)]).await.unwrap(), ["bo/a.png", "bo/b.txt"]);
    // 6개, 합계 100MB 초과, 이름 겹침, 이미 있는 이름은 전부 거절
    let six: Vec<_> = (0..6).map(|i| f(&format!("{i}.png"), 1)).collect();
    assert!(is_op(plan_upload(&s, &contents(), "bo/", &six).await));
    assert!(is_op(plan_upload(&s, &contents(), "bo/", &[f("a", MAX_UPLOAD_BYTES), f("b", 1)]).await));
    assert!(is_op(plan_upload(&s, &contents(), "bo/", &[f("a.png", 1), f("a.png", 1)]).await));
    assert!(is_op(plan_upload(&s, &contents(), "bo/", &[f("new.png", 1), f("taken.png", 1)]).await));
    assert!(is_op(plan_upload(&s, &readonly(), "bo/", &[f("a.png", 1)]).await));
    assert!(!s.calls().iter().any(|c| c.starts_with("put")));
  }

  #[tokio::test]
  async fn upload_file_sets_content_type_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    std::fs::write(&path, b"12345").unwrap();
    let s = fake(&["bo/taken.png"]);
    upload_file(&s, &contents(), "bo/a.png", &path).await.unwrap();
    assert!(s.calls().contains(&"put bo/a.png image/png".to_string()));
    assert_eq!(s.items.lock().unwrap()["bo/a.png"].size, 5);
    assert!(is_op(upload_file(&s, &contents(), "bo/taken.png", &path).await));
    assert_eq!(content_type("x/Y.JPG"), "image/jpeg");
    assert_eq!(content_type("page.html"), "application/octet-stream");
  }
}
