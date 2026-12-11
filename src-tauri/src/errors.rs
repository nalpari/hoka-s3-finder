use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use serde::Serialize;

#[derive(Debug)]
pub enum AppError {
  Op(String),
  LoginRequired,
  Remove { keys: Vec<String>, code: String },
  Aws { name: String, message: String },
}

#[derive(Debug, Serialize)]
pub struct Failure {
  pub ok: bool,
  pub message: String,
  pub auth: bool,
}

impl<E: ProvideErrorMetadata, R> From<SdkError<E, R>> for AppError {
  fn from(e: SdkError<E, R>) -> Self {
    AppError::Aws {
      name: e.code().unwrap_or("Error").to_string(),
      message: e.message().map(str::to_string).unwrap_or_else(|| e.to_string()),
    }
  }
}

// 뒤의 둘은 저장된 액세스 키가 폐기·변경된 경우: 다시 로그인하게 한다.
const LOGIN_REQUIRED: [&str; 5] = ["UnauthorizedException", "ExpiredToken", "ExpiredTokenException", "InvalidAccessKeyId", "SignatureDoesNotMatch"];

// 명령 오류를 화면에 보여 줄 실패 값으로.
pub fn to_failure(e: &AppError, context: &str) -> Failure {
  let fail = |message: String, auth: bool| Failure { ok: false, message, auth };
  let login = || fail("AWS 로그인이 없거나 만료됐습니다. 로그인을 누르세요".into(), true);
  match e {
    AppError::Op(m) => fail(m.clone(), false),
    AppError::LoginRequired => login(),
    AppError::Aws { name, .. } if LOGIN_REQUIRED.contains(&name.as_str()) => login(),
    AppError::Aws { name, .. } if name == "AccessDenied" => fail(format!("{context}: 권한이 없습니다 (AccessDenied)"), false),
    AppError::Aws { name, message } => fail(format!("{context}: {name}: {message}"), false),
    AppError::Remove { keys, code } => fail(
      format!("{context}: RemoveError: {}개를 지우지 못했습니다 ({code}): {}", keys.len(), keys.join(", ")),
      false,
    ),
  }
}

pub fn respond<T: Serialize>(r: Result<T, AppError>, context: &str) -> serde_json::Value {
  match r {
    Ok(data) => serde_json::json!({ "ok": true, "data": data }),
    Err(e) => serde_json::json!(to_failure(&e, context)),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use aws_sdk_s3::error::ErrorMetadata;
  use aws_sdk_s3::operation::get_object::GetObjectError;

  fn aws(name: &str) -> AppError {
    AppError::Aws { name: name.into(), message: "x".into() }
  }

  #[test]
  fn op_error_message_as_is() {
    let f = to_failure(&AppError::Op("이미 있는 key입니다: x".into()), "이름 바꾸기 a → x");
    assert_eq!((f.message.as_str(), f.auth), ("이미 있는 key입니다: x", false));
  }

  #[test]
  fn login_required_names_set_auth() {
    for e in [AppError::LoginRequired, aws("UnauthorizedException"), aws("ExpiredToken"), aws("ExpiredTokenException"), aws("InvalidAccessKeyId"), aws("SignatureDoesNotMatch")] {
      let f = to_failure(&e, "목록");
      assert!(f.auth);
      assert!(f.message.contains("로그인"));
    }
  }

  #[test]
  fn access_denied_has_context() {
    assert_eq!(to_failure(&aws("AccessDenied"), "삭제 bo/x.png").message, "삭제 bo/x.png: 권한이 없습니다 (AccessDenied)");
  }

  #[test]
  fn other_errors_are_context_name_message() {
    let e = AppError::Aws { name: "TypeError".into(), message: "boom".into() };
    assert_eq!(to_failure(&e, "목록").message, "목록: TypeError: boom");
  }

  #[test]
  fn remove_error_lists_keys() {
    let e = AppError::Remove { keys: vec!["a".into(), "b".into()], code: "AccessDenied".into() };
    assert_eq!(to_failure(&e, "삭제").message, "삭제: RemoveError: 2개를 지우지 못했습니다 (AccessDenied): a, b");
  }

  #[test]
  fn respond_wraps_ok_and_failure() {
    assert_eq!(respond(Ok(5), "x"), serde_json::json!({"ok": true, "data": 5}));
    assert_eq!(
      respond::<i32>(Err(AppError::LoginRequired), "x"),
      serde_json::json!({"ok": false, "message": "AWS 로그인이 없거나 만료됐습니다. 로그인을 누르세요", "auth": true})
    );
  }

  #[test]
  fn sdk_error_keeps_code_and_message() {
    let meta = ErrorMetadata::builder().code("ExpiredToken").message("gone").build();
    let e: SdkError<GetObjectError, ()> = SdkError::service_error(GetObjectError::generic(meta), ());
    match AppError::from(e) {
      AppError::Aws { name, message } => assert_eq!((name.as_str(), message.as_str()), ("ExpiredToken", "gone")),
      _ => panic!("Aws가 아님"),
    }
  }
}
