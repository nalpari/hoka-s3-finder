use crate::errors::AppError;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SsoConfig {
  pub start_url: String,
  pub region: String,
  pub role_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
  pub name: String,
  #[serde(default)]
  pub writable: bool,
}

// 환경(QD·PRD)마다 AWS 계정이 다르다. 같은 SSO 로그인과 역할로 들어간다.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Env {
  pub account_id: String,
  pub buckets: Vec<Bucket>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
  pub sso: SsoConfig,
  pub region: String,
  pub envs: Vec<Env>,
}

// 루트 config.json을 빌드 때 넣는다(프런트와 공용).
pub static CONFIG: LazyLock<Config> = LazyLock::new(|| {
  serde_json::from_str(include_str!("../../config.json")).expect("config.json이 올바르지 않습니다")
});

// 버킷 이름은 AWS 전체에서 하나뿐이라, 이름으로 어느 계정의 버킷인지 정해진다.
pub fn get_bucket(name: &str) -> Result<(&'static Bucket, &'static str), AppError> {
  CONFIG
    .envs
    .iter()
    .find_map(|e| e.buckets.iter().find(|b| b.name == name).map(|b| (b, e.account_id.as_str())))
    .ok_or_else(|| AppError::Op(format!("알 수 없는 버킷입니다: {name}")))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn loads_repo_config() {
    assert_eq!(CONFIG.region, "ap-northeast-2");
    let (qd, qd_account) = get_bucket("hoka-qd-contents").unwrap();
    assert!(qd.writable);
    assert_eq!(qd_account, "874927897637");
    assert!(!get_bucket("hoka-qd-interface-data").unwrap().0.writable);
    // PRD는 QD와 같게: contents는 쓰기, interface-data는 읽기 전용, 계정은 PRD
    for (name, writable) in [("hoka-prd-contents", true), ("hoka-prd-interface-data", false), ("hoka-stg-contents", true)] {
      let (b, account) = get_bucket(name).unwrap();
      assert_eq!((b.writable, account), (writable, "520183116823"), "{name}");
    }
  }

  #[test]
  fn unknown_bucket_is_error() {
    assert!(get_bucket("nope").is_err());
  }
}
