use crate::errors::AppError;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SsoConfig {
  pub start_url: String,
  pub region: String,
  pub account_id: String,
  pub role_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
  pub name: String,
  #[serde(default)]
  pub writable: bool,
  pub public_base_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
  pub sso: SsoConfig,
  pub region: String,
  pub buckets: Vec<Bucket>,
}

// 루트 config.json을 빌드 때 넣는다(프런트와 공용).
pub static CONFIG: LazyLock<Config> = LazyLock::new(|| {
  serde_json::from_str(include_str!("../../config.json")).expect("config.json이 올바르지 않습니다")
});

pub fn get_bucket(name: &str) -> Result<&'static Bucket, AppError> {
  CONFIG
    .buckets
    .iter()
    .find(|b| b.name == name)
    .ok_or_else(|| AppError::Op(format!("알 수 없는 버킷입니다: {name}")))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn loads_repo_config() {
    assert_eq!(CONFIG.region, "ap-northeast-2");
    assert!(get_bucket("hoka-qd-contents").unwrap().writable);
    assert!(!get_bucket("hoka-qd-interface-data").unwrap().writable);
  }

  #[test]
  fn unknown_bucket_is_error() {
    assert!(get_bucket("nope").is_err());
  }
}
