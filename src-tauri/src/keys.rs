use crate::errors::AppError;

// IAM 액세스 키 로그인. 키는 OS 보안 저장소(Windows 자격 증명 관리자, macOS 키체인)에만 둔다.

#[derive(Clone)]
pub struct AccessKey {
  pub id: String,
  pub secret: String,
}

impl AccessKey {
  // 화면에는 ID 끝 4자리만 보여 준다.
  pub fn tail(&self) -> String {
    let n = self.id.chars().count();
    self.id.chars().skip(n.saturating_sub(4)).collect()
  }
}

pub trait KeyStore: Send + Sync {
  fn load(&self) -> Option<AccessKey>;
  fn save(&self, key: &AccessKey) -> Result<(), AppError>;
  fn delete(&self) -> Result<(), AppError>;
}

pub struct OsKeyStore;

fn entry() -> keyring::Result<keyring::Entry> {
  keyring::Entry::new("com.hoka.s3-finder", "access-key")
}

fn op(what: &str, e: keyring::Error) -> AppError {
  AppError::Op(format!("{what}: {e}"))
}

impl KeyStore for OsKeyStore {
  // 비밀번호 칸 하나에 "ID\n비밀 키"로 넣는다.
  fn load(&self) -> Option<AccessKey> {
    let s = entry().ok()?.get_password().ok()?;
    let (id, secret) = s.split_once('\n')?;
    Some(AccessKey { id: id.into(), secret: secret.into() })
  }

  fn save(&self, key: &AccessKey) -> Result<(), AppError> {
    let what = "액세스 키를 저장하지 못했습니다";
    entry().map_err(|e| op(what, e))?.set_password(&format!("{}\n{}", key.id, key.secret)).map_err(|e| op(what, e))
  }

  fn delete(&self) -> Result<(), AppError> {
    let what = "액세스 키를 지우지 못했습니다";
    match entry().map_err(|e| op(what, e))?.delete_credential() {
      Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
      Err(e) => Err(op(what, e)),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn tail_is_last_four() {
    let k = |id: &str| AccessKey { id: id.into(), secret: String::new() };
    assert_eq!(k("AKIAABCD1234").tail(), "1234");
    assert_eq!(k("AB").tail(), "AB");
  }
}
