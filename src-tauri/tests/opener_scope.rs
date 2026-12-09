// capabilities/default.json의 opener URL 범위를 플러그인과 같은 방식(glob::Pattern::matches, deny 우선)으로 확인한다.
fn patterns(kind: &str) -> Vec<glob::Pattern> {
  let caps: serde_json::Value =
    serde_json::from_str(include_str!("../capabilities/default.json")).expect("default.json");
  let opener = caps["permissions"]
    .as_array()
    .unwrap()
    .iter()
    .find(|p| p["identifier"] == "opener:allow-open-url")
    .expect("opener:allow-open-url");
  opener[kind]
    .as_array()
    .map(|v| v.iter().map(|e| glob::Pattern::new(e["url"].as_str().unwrap()).unwrap()).collect())
    .unwrap_or_default()
}

fn allowed(url: &str) -> bool {
  !patterns("deny").iter().any(|p| p.matches(url)) && patterns("allow").iter().any(|p| p.matches(url))
}

#[test]
fn opens_aws_sso_verification_urls() {
  for url in [
    "https://device.sso.ap-northeast-2.amazonaws.com/?user_code=ABCD-EFGH",
    "https://d-xxxx.awsapps.com/start/#/device?user_code=ABCD-EFGH",
    "https://ssoins-xxxx.portal.ap-northeast-2.app.aws/device?user_code=ABCD-EFGH",
  ] {
    assert!(allowed(url), "{url}");
  }
}

#[test]
fn rejects_other_hosts_that_mention_aws_domains() {
  for url in [
    "https://evil.example/x.amazonaws.com/",
    "https://evil.example/x.awsapps.com/start",
    "https://evil.example/x.app.aws/",
    "https://evil.example?x.amazonaws.com/",
    "https://evil.example#x.amazonaws.com/",
    "https://x.amazonaws.com@evil.example/.amazonaws.com/",
    "https://evil.example\\x.amazonaws.com/",
    "http://device.sso.ap-northeast-2.amazonaws.com/",
    "https://evil.example/",
  ] {
    assert!(!allowed(url), "{url}");
  }
}
