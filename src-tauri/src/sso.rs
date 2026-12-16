use crate::errors::AppError;
use crate::store::iso_millis;
use async_trait::async_trait;
use aws_sdk_s3::primitives::{DateTime, DateTimeFormat};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};

// AWS SSO 기기 인증(AWS CLI와 같은 방식). 토큰은 앱 전용 파일에 두고 ~/.aws는 쓰지 않는다.
// shortcut: 토큰 자동 연장(refresh) 없음, 하루 한 번 로그인이 불편하면 CreateToken refresh_token 흐름 추가

pub struct DeviceAuth {
  pub device_code: String,
  pub user_code: String,
  pub verification_uri_complete: String,
  pub interval: Option<i32>,
  pub expires_in: i32,
}

#[derive(Clone)]
pub struct PendingLogin {
  pub client_id: String,
  pub client_secret: String,
  pub device_code: String,
  pub user_code: String,
  pub verification_uri_complete: String,
  pub interval: u64,
  pub expires_at_ms: i64,
}

// Debug는 테스트에서만: 접근 토큰이 로그에 찍히지 않게 한다.
#[cfg_attr(test, derive(Debug))]
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SsoToken {
  pub access_token: String,
  pub expires_at: String,
}

#[derive(Clone)]
pub struct RoleCredentials {
  pub access_key_id: String,
  pub secret_access_key: String,
  pub session_token: String,
  pub expiration_ms: i64,
}

#[async_trait]
pub trait SsoApi: Send + Sync {
  async fn register_client(&self) -> Result<(String, String), AppError>;
  async fn start_device_authorization(&self, client_id: &str, client_secret: &str, start_url: &str) -> Result<DeviceAuth, AppError>;
  async fn create_token(&self, p: &PendingLogin) -> Result<(String, i64), AppError>;
  async fn get_role_credentials(&self, access_token: &str, account_id: &str, role_name: &str) -> Result<RoleCredentials, AppError>;
  async fn logout(&self, access_token: &str) -> Result<(), AppError>;
}

pub struct AwsSso {
  pub oidc: aws_sdk_ssooidc::Client,
  pub sso: aws_sdk_sso::Client,
}

fn missing(what: &str) -> AppError {
  AppError::Aws { name: "Error".into(), message: format!("AWS 응답에 {what}이(가) 없습니다") }
}

#[async_trait]
impl SsoApi for AwsSso {
  async fn register_client(&self) -> Result<(String, String), AppError> {
    let r = self.oidc.register_client().client_name("hoka-s3-finder").client_type("public").send().await?;
    Ok((r.client_id.ok_or_else(|| missing("clientId"))?, r.client_secret.ok_or_else(|| missing("clientSecret"))?))
  }

  async fn start_device_authorization(&self, client_id: &str, client_secret: &str, start_url: &str) -> Result<DeviceAuth, AppError> {
    let r = self.oidc.start_device_authorization().client_id(client_id).client_secret(client_secret).start_url(start_url).send().await?;
    Ok(DeviceAuth {
      device_code: r.device_code.ok_or_else(|| missing("deviceCode"))?,
      user_code: r.user_code.ok_or_else(|| missing("userCode"))?,
      verification_uri_complete: r.verification_uri_complete.ok_or_else(|| missing("verificationUriComplete"))?,
      interval: (r.interval > 0).then_some(r.interval), // 응답에 없으면 0
      expires_in: r.expires_in,
    })
  }

  async fn create_token(&self, p: &PendingLogin) -> Result<(String, i64), AppError> {
    let r = self.oidc.create_token()
      .client_id(&p.client_id).client_secret(&p.client_secret).device_code(&p.device_code)
      .grant_type("urn:ietf:params:oauth:grant-type:device_code")
      .send().await?;
    Ok((r.access_token.ok_or_else(|| missing("accessToken"))?, r.expires_in as i64))
  }

  async fn get_role_credentials(&self, access_token: &str, account_id: &str, role_name: &str) -> Result<RoleCredentials, AppError> {
    let r = self.sso.get_role_credentials().access_token(access_token).account_id(account_id).role_name(role_name).send().await?;
    let c = r.role_credentials.ok_or_else(|| missing("roleCredentials"))?;
    Ok(RoleCredentials {
      access_key_id: c.access_key_id.ok_or_else(|| missing("accessKeyId"))?,
      secret_access_key: c.secret_access_key.ok_or_else(|| missing("secretAccessKey"))?,
      session_token: c.session_token.ok_or_else(|| missing("sessionToken"))?,
      expiration_ms: c.expiration,
    })
  }

  async fn logout(&self, access_token: &str) -> Result<(), AppError> {
    self.sso.logout().access_token(access_token).send().await?;
    Ok(())
  }
}

pub fn token_path() -> Result<PathBuf, AppError> {
  let home = dirs::home_dir().ok_or_else(|| AppError::Op("홈 폴더를 찾지 못했습니다".into()))?;
  Ok(home.join(".hoka-s3-finder").join("sso-token.json"))
}

pub async fn start_login(api: &dyn SsoApi, start_url: &str, now_ms: i64) -> Result<PendingLogin, AppError> {
  if start_url.is_empty() {
    return Err(AppError::Op("SSO 시작 URL이 설정되지 않았습니다".into()));
  }
  let (client_id, client_secret) = api.register_client().await?;
  let a = api.start_device_authorization(&client_id, &client_secret, start_url).await?;
  Ok(PendingLogin {
    client_id,
    client_secret,
    device_code: a.device_code,
    user_code: a.user_code,
    verification_uri_complete: a.verification_uri_complete,
    interval: a.interval.map_or(5, |i| i as u64),
    expires_at_ms: now_ms + a.expires_in as i64 * 1000,
  })
}

fn write_token(path: &Path, token: &SsoToken) -> std::io::Result<()> {
  use std::io::Write;
  let dir = path.parent().unwrap_or(Path::new("."));
  let mut db = std::fs::DirBuilder::new();
  db.recursive(true);
  #[cfg(unix)]
  std::os::unix::fs::DirBuilderExt::mode(&mut db, 0o700);
  db.create(dir)?;
  let mut oo = std::fs::OpenOptions::new();
  oo.write(true).create(true).truncate(true);
  #[cfg(unix)]
  std::os::unix::fs::OpenOptionsExt::mode(&mut oo, 0o600);
  oo.open(path)?.write_all(serde_json::to_string(token).expect("serialize").as_bytes())
}

// 사용자가 브라우저에서 승인할 때까지 기다린다. 거부·만료면 Op 오류.
pub async fn finish_login<S, Fut, F>(api: &dyn SsoApi, p: &PendingLogin, path: &Path, sleep: S, now: F) -> Result<SsoToken, AppError>
where
  S: Fn(u64) -> Fut,
  Fut: Future<Output = ()>,
  F: Fn() -> i64,
{
  let expired = || AppError::Op("로그인 시간이 지났습니다. 다시 로그인하세요".into());
  let mut interval = p.interval;
  loop {
    if now() >= p.expires_at_ms {
      return Err(expired());
    }
    match api.create_token(p).await {
      Ok((access_token, expires_in)) => {
        let expires_at = iso_millis(&DateTime::from_millis(now() + expires_in * 1000));
        let token = SsoToken { access_token, expires_at };
        write_token(path, &token).map_err(|e| AppError::Op(format!("토큰 파일을 저장하지 못했습니다: {e}")))?;
        return Ok(token);
      }
      Err(AppError::Aws { name, .. }) if name == "SlowDownException" => interval += 5,
      Err(AppError::Aws { name, .. }) if name == "AccessDeniedException" => {
        return Err(AppError::Op("브라우저에서 로그인을 거부했습니다".into()));
      }
      Err(AppError::Aws { name, .. }) if name == "ExpiredTokenException" => return Err(expired()),
      Err(AppError::Aws { name, .. }) if name == "AuthorizationPendingException" => {}
      Err(e) => return Err(e),
    }
    sleep(interval * 1000).await;
  }
}

// 없거나 깨진 파일, 만료는 모두 다시 로그인하면 덮어쓰는 LoginRequired.
pub fn read_token(path: &Path, now_ms: i64) -> Result<SsoToken, AppError> {
  let token: SsoToken = std::fs::read_to_string(path)
    .ok()
    .and_then(|s| serde_json::from_str(&s).ok())
    .ok_or(AppError::LoginRequired)?;
  let expires = DateTime::from_str(&token.expires_at, DateTimeFormat::DateTime).map_err(|_| AppError::LoginRequired)?;
  let expires_ms = expires.secs() * 1000 + (expires.subsec_nanos() / 1_000_000) as i64;
  if token.access_token.is_empty() || expires_ms <= now_ms {
    return Err(AppError::LoginRequired);
  }
  Ok(token)
}

// 서버 쪽 토큰 폐기는 되는 만큼만 하고(오프라인·만료여도), 로컬 토큰 파일은 반드시 지운다.
pub async fn logout(api: &dyn SsoApi, path: &Path) -> Result<(), AppError> {
  if let Ok(t) = read_token(path, now_ms()) {
    let _ = api.logout(&t.access_token).await;
  }
  match std::fs::remove_file(path) {
    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(AppError::Op(format!("로그인 정보를 지우지 못했습니다: {e}"))),
    _ => Ok(()),
  }
}

fn now_ms() -> i64 {
  std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

// 받은 자격 증명은 계정마다 만료 5분 전까지 다시 쓴다.
#[derive(Default)]
pub struct RoleCache {
  cached: tokio::sync::Mutex<HashMap<String, RoleCredentials>>,
}

impl RoleCache {
  pub async fn get(&self, api: &dyn SsoApi, path: &Path, account_id: &str, role_name: &str) -> Result<RoleCredentials, AppError> {
    // 네트워크 호출 동안에도 잠금을 쥔다: 동시에 온 요청이 한 번의 GetRoleCredentials를 함께 기다린다.
    let mut cached = self.cached.lock().await;
    if let Some(c) = cached.get(account_id).filter(|c| c.expiration_ms - 5 * 60_000 > now_ms()) {
      return Ok(c.clone());
    }
    let token = read_token(path, now_ms())?;
    let c = match api.get_role_credentials(&token.access_token, account_id, role_name).await {
      Err(AppError::Aws { name, .. }) if name == "UnauthorizedException" => return Err(AppError::LoginRequired),
      r => r?,
    };
    cached.insert(account_id.into(), c.clone());
    Ok(c)
  }

  pub async fn clear(&self) {
    self.cached.lock().await.clear();
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::collections::VecDeque;
  use std::sync::Mutex;

  // 메서드별 응답 큐. 마지막 응답은 반복한다.
  struct Queue<T: Clone>(Mutex<VecDeque<Result<T, String>>>);
  impl<T: Clone> Queue<T> {
    fn new(v: Vec<Result<T, &str>>) -> Self {
      Queue(Mutex::new(v.into_iter().map(|r| r.map_err(str::to_string)).collect()))
    }
    fn next(&self) -> Result<T, AppError> {
      let mut q = self.0.lock().unwrap();
      let r = if q.len() > 1 { q.pop_front().unwrap() } else { q.front().cloned().expect("no queued response") };
      r.map_err(|name| AppError::Aws { name, message: String::new() })
    }
  }
  impl Clone for DeviceAuth {
    fn clone(&self) -> Self {
      DeviceAuth {
        device_code: self.device_code.clone(),
        user_code: self.user_code.clone(),
        verification_uri_complete: self.verification_uri_complete.clone(),
        interval: self.interval,
        expires_in: self.expires_in,
      }
    }
  }

  struct Fake {
    register: Queue<(String, String)>,
    auth: Queue<DeviceAuth>,
    token: Queue<(String, i64)>,
    role: Queue<RoleCredentials>,
    logout: Queue<()>,
    calls: Mutex<Vec<String>>,
  }
  impl Fake {
    fn new() -> Self {
      Fake {
        register: Queue::new(vec![Ok(("c".into(), "s".into()))]),
        auth: Queue::new(vec![Ok(device_auth())]),
        token: Queue::new(vec![Ok(("t".into(), 28800))]),
        role: Queue::new(vec![Ok(creds(i64::MAX / 2))]),
        logout: Queue::new(vec![Ok(())]),
        calls: Mutex::new(vec![]),
      }
    }
    fn calls(&self) -> Vec<String> {
      self.calls.lock().unwrap().clone()
    }
    fn count(&self, name: &str) -> usize {
      self.calls().iter().filter(|c| c.split(' ').next() == Some(name)).count()
    }
  }
  #[async_trait]
  impl SsoApi for Fake {
    async fn register_client(&self) -> Result<(String, String), AppError> {
      self.calls.lock().unwrap().push("register".into());
      self.register.next()
    }
    async fn start_device_authorization(&self, _id: &str, _secret: &str, start_url: &str) -> Result<DeviceAuth, AppError> {
      self.calls.lock().unwrap().push(format!("start {start_url}"));
      self.auth.next()
    }
    async fn create_token(&self, _p: &PendingLogin) -> Result<(String, i64), AppError> {
      self.calls.lock().unwrap().push("token".into());
      self.token.next()
    }
    async fn get_role_credentials(&self, access_token: &str, account_id: &str, role_name: &str) -> Result<RoleCredentials, AppError> {
      self.calls.lock().unwrap().push(format!("role {access_token} {account_id} {role_name}"));
      self.role.next()
    }
    async fn logout(&self, access_token: &str) -> Result<(), AppError> {
      self.calls.lock().unwrap().push(format!("logout {access_token}"));
      self.logout.next()
    }
  }

  fn device_auth() -> DeviceAuth {
    DeviceAuth {
      device_code: "d".into(),
      user_code: "ABCD-EFGH".into(),
      verification_uri_complete: "https://x/?code=ABCD-EFGH".into(),
      interval: Some(5),
      expires_in: 600,
    }
  }
  fn creds(expiration_ms: i64) -> RoleCredentials {
    RoleCredentials { access_key_id: "a".into(), secret_access_key: "b".into(), session_token: "c".into(), expiration_ms }
  }
  fn pending() -> PendingLogin {
    PendingLogin {
      client_id: "c".into(),
      client_secret: "s".into(),
      device_code: "d".into(),
      user_code: "ABCD-EFGH".into(),
      verification_uri_complete: "https://x/?code=ABCD-EFGH".into(),
      interval: 5,
      expires_at_ms: 600_000,
    }
  }
  fn token_file() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("dir").join("sso-token.json");
    (d, f)
  }
  fn msg(e: AppError) -> String {
    match e {
      AppError::Op(m) => m,
      other => panic!("Op 아님: {other:?}"),
    }
  }
  async fn login(api: &Fake, file: &Path, p: &PendingLogin) -> SsoToken {
    finish_login(api, p, file, |_| async {}, || 0).await.unwrap()
  }

  #[tokio::test]
  async fn start_login_registers_then_starts_device_auth() {
    let api = Fake::new();
    let p = start_login(&api, "https://x.awsapps.com/start", 0).await.unwrap();
    assert_eq!(p.user_code, "ABCD-EFGH");
    assert_eq!(p.interval, 5);
    assert_eq!(p.expires_at_ms, 600_000);
    assert_eq!(api.calls()[1], "start https://x.awsapps.com/start");
  }

  #[tokio::test]
  async fn start_login_empty_url_is_op_error_without_calls() {
    let api = Fake::new();
    let e = start_login(&api, "", 0).await.err().unwrap();
    assert_eq!(msg(e), "SSO 시작 URL이 설정되지 않았습니다");
    assert!(api.calls().is_empty());
  }

  #[tokio::test]
  async fn finish_login_retries_on_pending_slows_down_and_saves() {
    let mut api = Fake::new();
    api.token = Queue::new(vec![Err("AuthorizationPendingException"), Err("SlowDownException"), Ok(("t".into(), 28800))]);
    let (_d, file) = token_file();
    let slept = Mutex::new(vec![]);
    let tok = finish_login(&api, &pending(), &file, |ms| { slept.lock().unwrap().push(ms); async {} }, || 0).await.unwrap();
    assert_eq!(*slept.lock().unwrap(), vec![5000, 10000]);
    assert_eq!(tok.access_token, "t");
    assert_eq!(tok.expires_at, "1970-01-01T08:00:00.000Z");
    let on_disk: SsoToken = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(on_disk, tok);
  }

  #[tokio::test]
  async fn finish_login_ends_on_denied_expired_and_deadline() {
    for (name, want) in [
      ("AccessDeniedException", "브라우저에서 로그인을 거부했습니다"),
      ("ExpiredTokenException", "로그인 시간이 지났습니다. 다시 로그인하세요"),
    ] {
      let mut api = Fake::new();
      api.token = Queue::new(vec![Err(name)]);
      let (_d, file) = token_file();
      let e = finish_login(&api, &pending(), &file, |_| async {}, || 0).await.err().unwrap();
      assert_eq!(msg(e), want);
    }
    let mut api = Fake::new();
    api.token = Queue::new(vec![Err("AuthorizationPendingException")]);
    let (_d, file) = token_file();
    let e = finish_login(&api, &pending(), &file, |_| async {}, || 600_000).await.err().unwrap();
    assert_eq!(msg(e), "로그인 시간이 지났습니다. 다시 로그인하세요");
  }

  #[tokio::test]
  async fn read_token_missing_or_expired_is_login_required() {
    let (_d, file) = token_file();
    assert!(matches!(read_token(&file, 0), Err(AppError::LoginRequired)));
    let mut api = Fake::new();
    api.token = Queue::new(vec![Ok(("t".into(), 60))]);
    login(&api, &file, &pending()).await;
    assert!(matches!(read_token(&file, 60_000), Err(AppError::LoginRequired)));
    assert_eq!(read_token(&file, 59_000).unwrap().access_token, "t");
  }

  #[tokio::test]
  async fn read_token_broken_json_is_login_required() {
    let (_d, file) = token_file();
    login(&Fake::new(), &file, &pending()).await;
    std::fs::write(&file, "{not json").unwrap();
    assert!(matches!(read_token(&file, 0), Err(AppError::LoginRequired)));
  }

  #[test]
  fn reads_token_written_by_electron() {
    let (_d, file) = token_file();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{"accessToken":"t","expiresAt":"2099-01-01T00:00:00.000Z"}"#).unwrap();
    assert_eq!(read_token(&file, 0).unwrap().access_token, "t");
  }

  #[tokio::test]
  async fn logout_revokes_token_and_removes_file() {
    let api = Fake::new();
    let (_d, file) = token_file();
    finish_login(&api, &PendingLogin { expires_at_ms: i64::MAX, ..pending() }, &file, |_| async {}, now_ms).await.unwrap();
    logout(&api, &file).await.unwrap();
    assert!(api.calls().contains(&"logout t".to_string()));
    assert!(!file.exists());
  }

  #[tokio::test]
  async fn logout_removes_file_even_if_revoke_fails() {
    let mut api = Fake::new();
    api.logout = Queue::new(vec![Err("ServiceUnavailable")]);
    let (_d, file) = token_file();
    finish_login(&api, &PendingLogin { expires_at_ms: i64::MAX, ..pending() }, &file, |_| async {}, now_ms).await.unwrap();
    logout(&api, &file).await.unwrap();
    assert!(!file.exists());
  }

  #[tokio::test]
  async fn logout_without_token_is_ok() {
    let api = Fake::new();
    let (_d, file) = token_file();
    logout(&api, &file).await.unwrap();
    assert_eq!(api.count("logout"), 0);
  }

  #[test]
  fn reads_token_without_millis() {
    let (_d, file) = token_file();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{"accessToken":"t","expiresAt":"2099-01-01T00:00:00Z"}"#).unwrap();
    assert_eq!(read_token(&file, 0).unwrap().access_token, "t");
  }

  #[tokio::test]
  async fn role_cache_refetches_within_five_minutes_of_expiry() {
    let mut api = Fake::new();
    api.role = Queue::new(vec![Ok(creds(now_ms() + 4 * 60_000))]);
    let (_d, file) = token_file();
    finish_login(&api, &PendingLogin { expires_at_ms: i64::MAX, ..pending() }, &file, |_| async {}, now_ms).await.unwrap();
    let cache = RoleCache::default();
    cache.get(&api, &file, "1", "r").await.unwrap();
    cache.get(&api, &file, "1", "r").await.unwrap();
    assert_eq!(api.count("role"), 2);
  }

  #[tokio::test]
  async fn role_cache_reuses_credentials_until_near_expiry() {
    let api = Fake::new();
    let (_d, file) = token_file();
    finish_login(&api, &PendingLogin { expires_at_ms: i64::MAX, ..pending() }, &file, |_| async {}, now_ms).await.unwrap();
    let cache = RoleCache::default();
    let first = cache.get(&api, &file, "1", "r").await.unwrap();
    cache.get(&api, &file, "1", "r").await.unwrap();
    assert_eq!(first.access_key_id, "a");
    assert_eq!(api.count("role"), 1);
    assert!(api.calls().contains(&"role t 1 r".to_string()));
  }

  // QD 자격 증명으로 PRD를 읽지 않게 계정마다 따로 받고 따로 다시 쓴다.
  #[tokio::test]
  async fn role_cache_is_per_account() {
    let mut api = Fake::new();
    api.role = Queue::new(vec![Ok(creds(i64::MAX / 2)), Ok(creds(i64::MAX / 2))]);
    let (_d, file) = token_file();
    finish_login(&api, &PendingLogin { expires_at_ms: i64::MAX, ..pending() }, &file, |_| async {}, now_ms).await.unwrap();
    let cache = RoleCache::default();
    for account in ["1", "2", "1"] {
      cache.get(&api, &file, account, "r").await.unwrap();
    }
    assert_eq!(api.count("role"), 2);
    assert!(api.calls().contains(&"role t 1 r".to_string()));
    assert!(api.calls().contains(&"role t 2 r".to_string()));
  }

  #[tokio::test]
  async fn role_cache_unauthorized_is_login_required() {
    let mut api = Fake::new();
    api.role = Queue::new(vec![Err("UnauthorizedException")]);
    let (_d, file) = token_file();
    finish_login(&api, &PendingLogin { expires_at_ms: i64::MAX, ..pending() }, &file, |_| async {}, now_ms).await.unwrap();
    let e = RoleCache::default().get(&api, &file, "1", "r").await.err().unwrap();
    assert!(matches!(e, AppError::LoginRequired));
  }

  #[tokio::test]
  async fn relogin_clears_cached_credentials() {
    let api = Fake::new();
    let (_d, file) = token_file();
    finish_login(&api, &PendingLogin { expires_at_ms: i64::MAX, ..pending() }, &file, |_| async {}, now_ms).await.unwrap();
    let cache = RoleCache::default();
    cache.get(&api, &file, "1", "r").await.unwrap();
    cache.clear().await;
    cache.get(&api, &file, "1", "r").await.unwrap();
    assert_eq!(api.count("role"), 2);
  }
}
