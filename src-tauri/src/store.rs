use std::path::Path;

use async_trait::async_trait;
use aws_sdk_s3::primitives::{ByteStream, DateTime};
use aws_sdk_s3::types::{Delete, ObjectIdentifier};
use aws_sdk_s3::Client;

use crate::errors::AppError;
use crate::ops::{S3Item, Store};

pub struct S3Store {
  pub client: Client,
}

// JS encodeURIComponent와 같은 집합: 영숫자와 -_.!~*'() 만 그대로.
fn encode_component(s: &str) -> String {
  let mut out = String::new();
  for b in s.bytes() {
    if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
      out.push(b as char);
    } else {
      out.push_str(&format!("%{b:02X}"));
    }
  }
  out
}

pub fn copy_source(bucket: &str, key: &str) -> String {
  let path: Vec<String> = key.split('/').map(encode_component).collect();
  format!("{bucket}/{}", path.join("/"))
}

// JS toISOString()과 같은 꼴: YYYY-MM-DDTHH:MM:SS.mmmZ
pub fn iso_millis(dt: &DateTime) -> String {
  let secs = dt.secs();
  let millis = dt.subsec_nanos() / 1_000_000;
  let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
  // days → 민간 날짜 (Howard Hinnant의 civil_from_days)
  let z = days + 719_468;
  let era = z.div_euclid(146_097);
  let doe = z.rem_euclid(146_097);
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = doy - (153 * mp + 2) / 5 + 1;
  let m = if mp < 10 { mp + 3 } else { mp - 9 };
  let y = yoe + era * 400 + i64::from(m <= 2);
  format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[async_trait]
impl Store for S3Store {
  async fn list(&self, bucket: &str, prefix: &str) -> Result<Vec<S3Item>, AppError> {
    let mut items = Vec::new();
    let mut token: Option<String> = None;
    loop {
      let res = self.client.list_objects_v2().bucket(bucket).prefix(prefix).set_continuation_token(token).send().await?;
      for o in res.contents() {
        // key 없는 항목은 건너뛴다. 빈 key는 ops의 접두어 자르기에서 패닉을 낼 수 있다.
        let Some(key) = o.key() else { continue };
        items.push(S3Item {
          key: key.to_string(),
          size: o.size().unwrap_or(0),
          last_modified: o.last_modified().map(iso_millis).unwrap_or_default(),
        });
      }
      token = if res.is_truncated() == Some(true) { res.next_continuation_token().map(str::to_string) } else { None };
      if token.is_none() {
        return Ok(items);
      }
    }
  }

  async fn exists(&self, bucket: &str, key: &str) -> Result<bool, AppError> {
    match self.client.head_object().bucket(bucket).key(key).send().await {
      Ok(_) => Ok(true),
      Err(e) => {
        let not_found = e.as_service_error().is_some_and(|s| s.is_not_found())
          || e.raw_response().is_some_and(|r| r.status().as_u16() == 404);
        if not_found { Ok(false) } else { Err(e.into()) }
      }
    }
  }

  async fn copy(&self, bucket: &str, from: &str, to: &str) -> Result<(), AppError> {
    self.client.copy_object().bucket(bucket).key(to).copy_source(copy_source(bucket, from)).send().await?;
    Ok(())
  }

  async fn remove(&self, bucket: &str, keys: &[String]) -> Result<(), AppError> {
    let mut failed: Vec<(String, String)> = Vec::new();
    for chunk in keys.chunks(1000) {
      let objects = chunk
        .iter()
        .map(|k| ObjectIdentifier::builder().key(k).build().map_err(|e| AppError::Op(e.to_string())))
        .collect::<Result<Vec<_>, _>>()?;
      let delete = Delete::builder().set_objects(Some(objects)).quiet(true).build().map_err(|e| AppError::Op(e.to_string()))?;
      let res = self.client.delete_objects().bucket(bucket).delete(delete).send().await?;
      for e in res.errors() {
        failed.push((e.key().unwrap_or_default().to_string(), e.code().unwrap_or_default().to_string()));
      }
    }
    match failed.first() {
      None => Ok(()),
      Some((_, code)) => Err(AppError::Remove { code: code.clone(), keys: failed.iter().map(|(k, _)| k.clone()).collect() }),
    }
  }

  async fn put(&self, bucket: &str, key: &str, file: Option<&Path>, content_type: &str) -> Result<(), AppError> {
    // 파일은 디스크에서 흘려 보내 100MB도 메모리에 다 올리지 않는다.
    let body = match file {
      Some(p) => ByteStream::from_path(p).await.map_err(|e| AppError::Op(format!("파일을 읽지 못했습니다: {e}")))?,
      None => ByteStream::from_static(b""),
    };
    // If-None-Match: * 는 같은 key가 생겨 있으면 S3가 쓰기를 거절한다. 확인과 쓰기 사이에 누가 먼저 올려도 덮어쓰지 않는다.
    let mut req = self.client.put_object().bucket(bucket).key(key).if_none_match("*").content_type(content_type).body(body);
    // SVG는 안에 스크립트가 있을 수 있어 공개 URL을 직접 열면 내려받게 한다. <img>로 쓸 때는 그대로 보인다.
    if content_type.starts_with("image/svg") {
      req = req.content_disposition("attachment");
    }
    match req.send().await {
      Ok(_) => Ok(()),
      Err(e) if e.raw_response().is_some_and(|r| matches!(r.status().as_u16(), 409 | 412)) => {
        Err(AppError::Op(format!("같은 이름의 파일이 이미 있습니다: {key}")))
      }
      Err(e) => Err(e.into()),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use aws_sdk_s3::error::ErrorMetadata;
  use aws_sdk_s3::operation::copy_object::CopyObjectOutput;
  use aws_sdk_s3::operation::delete_objects::DeleteObjectsOutput;
  use aws_sdk_s3::operation::head_object::{HeadObjectError, HeadObjectOutput};
  use aws_sdk_s3::operation::list_objects_v2::ListObjectsV2Output;
  use aws_sdk_s3::types::{error::NotFound, Error as DelError, Object};
  use aws_sdk_s3::config::http::HttpResponse;
  use aws_sdk_s3::primitives::SdkBody;
  use aws_smithy_mocks::{mock, mock_client, RuleMode};
  use std::sync::{Arc, Mutex};

  fn store(client: Client) -> S3Store {
    S3Store { client }
  }
  fn obj(key: &str, size: i64) -> Object {
    Object::builder().key(key).size(size).last_modified(DateTime::from_secs(0)).build()
  }

  #[test]
  fn copy_source_encodes_each_segment() {
    assert_eq!(copy_source("b", "가 나/x+y.png"), "b/%EA%B0%80%20%EB%82%98/x%2By.png");
  }

  #[test]
  fn iso_millis_matches_to_iso_string() {
    assert_eq!(iso_millis(&DateTime::from_secs(0)), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso_millis(&DateTime::from_millis(1_796_083_200_123)), "2026-12-01T00:00:00.123Z");
    assert_eq!(iso_millis(&DateTime::from_millis(951_782_400_000)), "2000-02-29T00:00:00.000Z");
    assert_eq!(iso_millis(&DateTime::from_millis(-1)), "1969-12-31T23:59:59.999Z");
  }

  #[tokio::test]
  async fn list_follows_continuation_token() {
    // 두 번째 규칙은 토큰 "t"를 보낸 요청만 받으니, 호출 수가 곧 토큰 확인이다.
    let first = mock!(Client::list_objects_v2)
      .match_requests(|r| r.continuation_token().is_none() && r.prefix() == Some("p/"))
      .then_output(|| ListObjectsV2Output::builder().contents(obj("a", 1)).is_truncated(true).next_continuation_token("t").build());
    let second = mock!(Client::list_objects_v2)
      .match_requests(|r| r.continuation_token() == Some("t") && r.prefix() == Some("p/"))
      .then_output(|| ListObjectsV2Output::builder().contents(obj("b", 2)).is_truncated(false).build());
    let client = mock_client!(aws_sdk_s3, RuleMode::MatchAny, [&first, &second]);
    let items = store(client).list("bk", "p/").await.unwrap();
    assert_eq!(
      items,
      vec![
        S3Item { key: "a".into(), size: 1, last_modified: "1970-01-01T00:00:00.000Z".into() },
        S3Item { key: "b".into(), size: 2, last_modified: "1970-01-01T00:00:00.000Z".into() },
      ]
    );
    assert_eq!((first.num_calls(), second.num_calls()), (1, 1));
  }

  #[tokio::test]
  async fn list_skips_objects_without_key() {
    let rule = mock!(Client::list_objects_v2)
      .then_output(|| ListObjectsV2Output::builder().contents(Object::builder().size(3).build()).contents(obj("a", 1)).build());
    let items = store(mock_client!(aws_sdk_s3, [&rule])).list("bk", "").await.unwrap();
    assert_eq!(items.iter().map(|i| i.key.as_str()).collect::<Vec<_>>(), ["a"]);
  }

  #[tokio::test]
  async fn remove_reports_all_failed_keys() {
    let rule = mock!(Client::delete_objects).then_output(|| {
      DeleteObjectsOutput::builder()
        .errors(DelError::builder().key("a").code("AccessDenied").build())
        .errors(DelError::builder().key("b").code("AccessDenied").build())
        .build()
    });
    let client = mock_client!(aws_sdk_s3, [&rule]);
    match store(client).remove("bk", &["a".into(), "b".into(), "c".into()]).await {
      Err(AppError::Remove { keys, code }) => assert_eq!((keys, code.as_str()), (vec!["a".to_string(), "b".to_string()], "AccessDenied")),
      other => panic!("{other:?}"),
    }
  }

  #[tokio::test]
  async fn remove_sends_in_chunks_of_1000() {
    let sizes: Arc<Mutex<Vec<usize>>> = Arc::default();
    let seen = sizes.clone();
    let rule = mock!(Client::delete_objects)
      .match_requests(move |r| {
        seen.lock().unwrap().push(r.delete().unwrap().objects().len());
        true
      })
      .sequence()
      .output(|| DeleteObjectsOutput::builder().build())
      .times(2)
      .build();
    let client = mock_client!(aws_sdk_s3, [&rule]);
    let keys: Vec<String> = (0..1001).map(|i| format!("k{i}")).collect();
    store(client).remove("bk", &keys).await.unwrap();
    assert_eq!(*sizes.lock().unwrap(), vec![1000, 1]);
  }

  #[tokio::test]
  async fn exists_false_on_not_found_else_error() {
    let ok = mock!(Client::head_object).then_output(|| HeadObjectOutput::builder().build());
    assert!(store(mock_client!(aws_sdk_s3, [&ok])).exists("bk", "a").await.unwrap());

    let nf = mock!(Client::head_object).then_error(|| HeadObjectError::NotFound(NotFound::builder().build()));
    assert!(!store(mock_client!(aws_sdk_s3, [&nf])).exists("bk", "a").await.unwrap());

    let denied = mock!(Client::head_object)
      .then_error(|| HeadObjectError::generic(ErrorMetadata::builder().code("AccessDenied").message("no").build()));
    match store(mock_client!(aws_sdk_s3, [&denied])).exists("bk", "a").await {
      Err(AppError::Aws { name, .. }) => assert_eq!(name, "AccessDenied"),
      other => panic!("{other:?}"),
    }
  }

  #[tokio::test]
  async fn exists_false_on_raw_404_without_typed_not_found() {
    let raw = mock!(Client::head_object)
      .then_http_response(|| HttpResponse::new(404.try_into().unwrap(), SdkBody::from("<Error><Code>NoSuchKey</Code></Error>")));
    assert!(!store(mock_client!(aws_sdk_s3, [&raw])).exists("bk", "a").await.unwrap());
  }

  #[tokio::test]
  async fn put_never_overwrites_and_svg_downloads() {
    use aws_sdk_s3::operation::put_object::PutObjectOutput;
    let svg = mock!(Client::put_object)
      .match_requests(|r| r.if_none_match() == Some("*") && r.content_disposition() == Some("attachment"))
      .then_output(|| PutObjectOutput::builder().build());
    store(mock_client!(aws_sdk_s3, [&svg])).put("bk", "a.svg", None, "image/svg+xml").await.unwrap();
    let png = mock!(Client::put_object)
      .match_requests(|r| r.if_none_match() == Some("*") && r.content_disposition().is_none())
      .then_output(|| PutObjectOutput::builder().build());
    store(mock_client!(aws_sdk_s3, [&png])).put("bk", "a.png", None, "image/png").await.unwrap();
    let taken = mock!(Client::put_object)
      .then_http_response(|| HttpResponse::new(412.try_into().unwrap(), SdkBody::from("<Error><Code>PreconditionFailed</Code></Error>")));
    match store(mock_client!(aws_sdk_s3, [&taken])).put("bk", "a.png", None, "image/png").await {
      Err(AppError::Op(m)) => assert_eq!(m, "같은 이름의 파일이 이미 있습니다: a.png"),
      other => panic!("{other:?}"),
    }
  }

  #[tokio::test]
  async fn copy_uses_encoded_source() {
    let rule = mock!(Client::copy_object)
      .match_requests(|r| r.bucket() == Some("bk") && r.key() == Some("z/1") && r.copy_source() == Some("bk/a%20b/1"))
      .then_output(|| CopyObjectOutput::builder().build());
    let client = mock_client!(aws_sdk_s3, [&rule]);
    store(client).copy("bk", "a b/1", "z/1").await.unwrap();
    assert_eq!(rule.num_calls(), 1);
  }
}
