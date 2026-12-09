# Tauri + Rust 전환 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Electron + Next 서버 액션으로 된 hoka-s3-finder를, S3·SSO 일을 Rust(Tauri 명령)가 하고 화면은 정적 Next 내보내기인 Tauri 2 앱으로 바꾼다.

**Architecture:** `src-tauri/`의 Rust가 명령 7개를 제공한다. 이름 바꾸기·삭제 규칙은 `Store` 트레이트 위에서, 로그인은 `SsoApi` 트레이트 위에서 돌아 가짜로 테스트한다. 화면은 `output: 'export'`로 정적 파일이 되고, `src/app/actions.ts`는 같은 함수 이름으로 `invoke`를 부르는 래퍼가 된다. 설정은 루트 `config.json` 한 파일을 TS와 Rust가 같이 읽는다.

**Tech Stack:** Tauri 2, Rust stable(2021 edition), aws-config / aws-sdk-s3 / aws-sdk-sso / aws-sdk-ssooidc, tokio, serde, tauri-plugin-dialog, tauri-plugin-opener, aws-smithy-mocks·tempfile(테스트), Next.js 16 정적 내보내기, pnpm 12.

**Spec:** `docs/superpowers/specs/2026-12-09-tauri-rewrite-design.md` (기능·안전장치 원본은 `docs/superpowers/specs/2026-12-04-s3-explorer-design.md`)

## Global Constraints

- 사용자에게 보이는 한국어 문구는 지금 TS 코드(`src/lib/s3-ops.ts`, `sso.ts`, `errors.ts`)의 문자열을 글자 그대로 옮긴다.
- 토큰 파일: `~/.hoka-s3-finder/sso-token.json`, JSON `{"accessToken": string, "expiresAt": ISO 문자열}`. 유닉스에서 디렉터리 0700, 파일 0600. `~/.aws`는 읽지도 쓰지도 않는다(개발용 프로필 접속 제외).
- client secret·device code·자격 증명은 Rust 밖(웹뷰)으로 내보내지 않는다.
- 명령의 반환 JSON: 성공 `{ ok: true, data }`, 실패 `{ ok: false, message, auth }`(지금 `ActionResult`와 같은 모양).
- `lastModified` 문자열은 JS `toISOString()`과 같은 꼴(`1970-01-01T00:00:00.000Z`, 밀리초 3자리, `Z`)이다. 화면이 문자열 비교로 최신을 고른다.
- 앱 이름 `HOKA S3 Finder`, identifier `com.hoka.s3-finder`, 창 1440×900, 버전은 `package.json` 하나가 기준.
- `S3_FINDER_DEV_PROFILE`은 `cfg(debug_assertions)` 빌드에서만 읽는다.
- 미리 서명된 URL 5분(300초), 텍스트 미리보기 앞 102,400바이트, 폴더 한도 1,000개, DeleteObjects 1,000개씩.
- 커밋 메시지: `<type>: <한글 subject>` (프로젝트 hoka-cnp 규칙), 끝에 `Co-Authored-By` 줄.

## Review Focus

1. **Electron판이 써 둔 토큰 파일**(`expiresAt`이 `"2026-12-09T10:00:00.000Z"` 꼴)을 Rust가 그대로 읽어야 한다. 못 읽으면 모두 다시 로그인한다. → Task 4 `reads_token_written_by_electron`.
2. **다시 로그인한 뒤 이전 역할 자격 증명 캐시가 남는 것.** 지금 TS는 로그인 뒤 `connect()`로 버린다. → Task 4 `relogin_clears_cached_credentials`.
3. **내려받기 중 실패하면 반쯤 쓴 파일이 남는 것.** 사용자는 깨진 파일을 정상으로 안다. → Task 5 `failed_download_removes_partial_file`.
4. **한글·공백·`+`가 든 key**: 복사 원본 인코딩, 내려받기 기본 파일 이름. → Task 3 `copy_source_encodes_each_segment`, Task 6 기본 파일 이름은 key의 마지막 조각 그대로.
5. **로그인 시작 없이 완료를 부르거나 두 번 부르는 것** → "로그인을 다시 시작하세요". → Task 5 `finish_login_without_start`.

---

## File Structure

```
config.json                      설정(SSO·리전·버킷). TS와 Rust가 같이 읽음
src-tauri/
  Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/
  src/main.rs                    hoka_s3_finder_lib::run() 호출만
  src/lib.rs                     Tauri 앱 조립: 상태, 플러그인, 명령 등록
  src/config.rs                  Config 타입 + include_str!("../../config.json") 파싱, get_bucket
  src/errors.rs                  AppError, Failure, to_failure, AWS SDK 오류 변환
  src/ops.rs                     S3Item, Store 트레이트, rename_entry, delete_entry (+ 테스트)
  src/store.rs                   S3Store(aws-sdk-s3) + copy_source (+ mocks 테스트)
  src/sso.rs                     SsoApi 트레이트, AwsSso, start_login, finish_login, read_token, RoleCredentials 캐시
  src/commands.rs                명령 7개, AppState, s3 클라이언트 만들기, 미리보기, 내려받기
src/config.ts                    config.json을 타입 붙여 내보냄(경로 유지)
src/app/actions.ts               invoke 래퍼(같은 함수 이름) + downloadAction
src/lib/view.ts                  S3Item·MAX_FOLDER_OBJECTS를 여기로 옮김
지움: electron/, electron-builder.yml, src/lib/{s3-ops,s3-store,sso,errors,local-host,test-sender}.ts 와 각 .test.ts
```

---

### Task 1: Rust 개발 환경과 Tauri 뼈대

**Files:**
- Create: `src-tauri/` (Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/, src/main.rs, src/lib.rs, src/config.rs), `config.json`
- Modify: `package.json`, `src/config.ts`, `.gitignore`

**Interfaces:**
- Produces: `config::Config { sso: SsoConfig { start_url, region, account_id, role_name }, region: String, buckets: Vec<Bucket> }`, `config::Bucket { name: String, writable: bool /*없으면 false*/, public_base_url: Option<String> }`, `config::CONFIG: LazyLock<Config>`, `config::get_bucket(name: &str) -> Result<&'static Bucket, AppError>` (Task 2의 AppError가 생기기 전에는 `Result<_, String>`로 두고 Task 2에서 바꾼다). serde는 `rename_all = "camelCase"`.

- [ ] **Step 1: 사용자 확인 후 Rust 도구 설치.** 이 PC에는 cargo와 Visual Studio Build Tools가 없다. 사용자에게 아래 두 설치를 확인받고 실행한다. `winget install --id Rustlang.Rustup -e`, `winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"`. 새 셸에서 `cargo --version`이 나오면 통과.
- [ ] **Step 2: `config.json` 만들기.** `src/config.ts`의 `CONFIG` 값을 그대로 옮긴다(`writable`, `publicBaseUrl` 키 이름 유지). `src/config.ts`는 `import raw from '../config.json'`을 기존 `CONFIG` 타입으로 내보내는 몇 줄로 줄인다. 확인: `pnpm exec tsc --noEmit` 통과.
- [ ] **Step 3: Tauri 뼈대.** `pnpm add -D @tauri-apps/cli@^2`, `pnpm add @tauri-apps/api@^2 @tauri-apps/plugin-dialog@^2 @tauri-apps/plugin-opener@^2`, `pnpm tauri init` 후 `tauri.conf.json`을 맞춘다: `productName "HOKA S3 Finder"`, `identifier "com.hoka.s3-finder"`, `version "../package.json"`, `build.devUrl "http://127.0.0.1:3000"`, `build.frontendDist "../out"`, `beforeDevCommand "pnpm dev"`, `beforeBuildCommand "pnpm build"`, 창 하나 1440×900 제목 `HOKA S3 Finder`, `bundle.targets ["nsis","dmg"]`, CSP `default-src 'self'; img-src 'self' data: https://*.amazonaws.com; style-src 'self' 'unsafe-inline'; font-src 'self'`. `capabilities/default.json`에 `core:default`, `dialog:allow-save`, `opener:allow-open-url`. Cargo 의존성은 Tech Stack 목록. `package.json` scripts에 `"tauri": "tauri"`, `"test:rust": "cargo test --manifest-path src-tauri/Cargo.toml"`. `.gitignore`에 `/src-tauri/target`.
- [ ] **Step 4: config 테스트 먼저.** `src-tauri/src/config.rs`:

```rust
#[test] fn loads_repo_config() {
    assert_eq!(CONFIG.region, "ap-northeast-2");
    assert!(get_bucket("hoka-qd-contents").unwrap().writable);
    assert!(!get_bucket("hoka-qd-interface-data").unwrap().writable);
}
#[test] fn unknown_bucket_is_error() { assert!(get_bucket("nope").is_err()); }
```

- [ ] **Step 5: `cargo test --manifest-path src-tauri/Cargo.toml` 실패 확인 → 구현 → 통과 확인.** 알 수 없는 버킷 메시지: `알 수 없는 버킷입니다: {name}`.
- [ ] **Step 6: `pnpm tauri dev`로 창이 뜨고 기존 화면이 보이는지 확인.** 이 단계는 아직 Next dev 서버의 서버 액션으로 돈다.
- [ ] **Step 7: Commit** `chore: Tauri 뼈대와 공용 설정 파일 추가`

### Task 2: 오류 변환 (errors.rs)

**Files:** Create `src-tauri/src/errors.rs`; Modify `config.rs`(get_bucket이 AppError 반환)

**Interfaces:**
- Produces:
  - `enum AppError { Op(String), LoginRequired, Remove { keys: Vec<String>, code: String }, Aws { name: String, message: String } }`
  - `impl<E: ProvideErrorMetadata, R> From<SdkError<E, R>> for AppError` → `Aws { name: code 또는 "Error", message }`
  - `#[derive(Serialize)] struct Failure { ok: bool /*false*/, message: String, auth: bool }`
  - `fn to_failure(e: &AppError, context: &str) -> Failure`
  - `type CmdResult<T> = Result<Ok<T>, Failure>`가 아니라 명령은 `serde_json::Value`를 돌려준다: `fn respond<T: Serialize>(r: Result<T, AppError>, context: &str) -> serde_json::Value` (`{ok:true,data}` 또는 Failure).
  - `Remove`의 표시 문자열: `{n}개를 지우지 못했습니다 ({code}): {keys를 ", "로}`

- [ ] **Step 1: 테스트(지금 `errors.test.ts`를 옮김)**

```rust
#[test] fn op_error_message_as_is() {
    let f = to_failure(&AppError::Op("이미 있는 key입니다: x".into()), "이름 바꾸기 a → x");
    assert_eq!((f.message.as_str(), f.auth), ("이미 있는 key입니다: x", false));
}
#[test] fn login_required_names_set_auth() {
    for e in [AppError::LoginRequired, aws("UnauthorizedException"), aws("ExpiredToken"), aws("ExpiredTokenException")] {
        let f = to_failure(&e, "목록");
        assert!(f.auth); assert!(f.message.contains("로그인"));
    }
}
#[test] fn access_denied_has_context() {
    assert_eq!(to_failure(&aws("AccessDenied"), "삭제 bo/x.png").message, "삭제 bo/x.png: 권한이 없습니다 (AccessDenied)");
}
#[test] fn other_errors_are_context_name_message() {
    let e = AppError::Aws { name: "TypeError".into(), message: "boom".into() };
    assert_eq!(to_failure(&e, "목록").message, "목록: TypeError: boom");
}
// aws(name) = AppError::Aws { name, message: "x" }
```

- [ ] **Step 2: 실패 확인 → 구현 → `cargo test errors` 통과.** 로그인 안내 문구: `AWS 로그인이 없거나 만료됐습니다. 로그인을 누르세요`. `Remove`는 "그 밖의 오류" 규칙(name `RemoveError`).
- [ ] **Step 3: Commit** `feat: Rust 오류를 화면 실패 값으로 바꾸는 규칙 추가`

### Task 3: 이름 바꾸기·삭제 규칙과 S3 Store (ops.rs, store.rs)

**Files:** Create `src-tauri/src/ops.rs`, `src-tauri/src/store.rs`

**Interfaces:**
- Consumes: `AppError`, `config::Bucket`
- Produces:
  - `#[derive(Serialize, Clone)] #[serde(rename_all="camelCase")] struct S3Item { key: String, size: i64, last_modified: String }`
  - `pub const MAX_FOLDER_OBJECTS: usize = 1000;`
  - `#[async_trait] trait Store: Send + Sync { async fn list(&self, bucket:&str, prefix:&str) -> Result<Vec<S3Item>, AppError>; async fn exists(&self, bucket:&str, key:&str) -> Result<bool, AppError>; async fn copy(&self, bucket:&str, from:&str, to:&str) -> Result<(), AppError>; async fn remove(&self, bucket:&str, keys:&[String]) -> Result<(), AppError>; }` (`remove`는 하나라도 실패하면 `AppError::Remove`)
  - `async fn rename_entry(store:&dyn Store, bucket:&Bucket, from:&str, to:&str) -> Result<usize, AppError>`
  - `async fn delete_entry(store:&dyn Store, bucket:&Bucket, key:&str) -> Result<usize, AppError>`
  - `struct S3Store { client: aws_sdk_s3::Client }` + `impl Store`, `fn copy_source(bucket:&str, key:&str) -> String`, `fn iso_millis(dt: &aws_smithy_types::DateTime) -> String`

- [ ] **Step 1: ops 테스트.** `s3-ops.test.ts`의 14개 경우를 같은 이름·같은 단언으로 옮긴다. 가짜 Store는 `Mutex<BTreeMap<String,S3Item>>` + 호출 기록 `Vec<String>`(`"list {prefix}"`, `"copy {from} {to}"` 등) + `fail_copy_on`/`fail_remove_on`. 꼭 들어갈 단언: 폴더 이름 바꾸기에서 첫 `remove` 앞의 `copy`가 3개, 복사 실패 후 키가 원래대로, 읽기 전용이면 호출 기록이 비어 있음, 1,001개 거부·1,000개 허용, 원본 일부 삭제 실패 시 메시지에 `원본 1개를 지우지 못했습니다`와 `a/2`가 있고 키가 `["a/2","z/1","z/2"]`.
- [ ] **Step 2: 실패 확인 → `ops.rs` 구현(`s3-ops.ts`를 같은 순서·같은 문구로) → 통과.**
- [ ] **Step 3: store 테스트(`s3-store.test.ts` 옮김, `aws-smithy-mocks`의 `mock!`/`mock_client!` 사용):**
  - `copy_source_encodes_each_segment`: `copy_source("b", "가 나/x+y.png") == "b/%EA%B0%80%20%EB%82%98/x%2By.png"` (JS `encodeURIComponent`와 같은 집합: 영숫자와 `-_.!~*'()`만 그대로)
  - `list_follows_continuation_token`: 두 페이지 → 항목 2개, 두 번째 요청의 continuation token `"t"`, `last_modified == "1970-01-01T00:00:00.000Z"`
  - `remove_reports_all_failed_keys`: Errors 두 개 → `AppError::Remove { keys: ["a","b"], .. }`
  - `remove_sends_in_chunks_of_1000`: 1,001개 → 요청 2번(1000, 1)
  - `exists_false_on_not_found_else_error`
  - `copy_uses_encoded_source`
- [ ] **Step 4: 실패 확인 → `store.rs` 구현 → 통과.** `exists`는 서비스 오류 `NotFound`거나 HTTP 404면 false.
- [ ] **Step 5: Commit** `feat: 이름 바꾸기·삭제 규칙과 S3 Store를 Rust로 이전`

### Task 4: SSO 로그인과 역할 자격 증명 (sso.rs)

**Files:** Create `src-tauri/src/sso.rs`

**Interfaces:**
- Consumes: `AppError`, `config::SsoConfig`
- Produces:
  - `#[async_trait] trait SsoApi: Send + Sync { async fn register_client(&self) -> Result<(String,String), AppError>; async fn start_device_authorization(&self, client_id:&str, client_secret:&str, start_url:&str) -> Result<DeviceAuth, AppError>; async fn create_token(&self, p:&PendingLogin) -> Result<(String /*access_token*/, i64 /*expires_in*/), AppError>; async fn get_role_credentials(&self, access_token:&str, account_id:&str, role_name:&str) -> Result<RoleCredentials, AppError>; }` — 오류 이름은 AWS 코드 그대로 `AppError::Aws{name}`
  - `struct AwsSso { oidc: aws_sdk_ssooidc::Client, sso: aws_sdk_sso::Client }` + `impl SsoApi` (`client_name "hoka-s3-finder"`, `client_type "public"`, grant type `urn:ietf:params:oauth:grant-type:device_code`)
  - `struct DeviceAuth { device_code, user_code, verification_uri_complete: String, interval: Option<i32>, expires_in: i32 }`
  - `#[derive(Clone)] struct PendingLogin { client_id, client_secret, device_code, user_code, verification_uri_complete: String, interval: u64, expires_at_ms: i64 }`
  - `#[derive(Serialize, Deserialize)] #[serde(rename_all="camelCase")] struct SsoToken { access_token: String, expires_at: String }`
  - `#[derive(Clone)] struct RoleCredentials { access_key_id, secret_access_key, session_token: String, expiration_ms: i64 }`
  - `fn token_path() -> PathBuf` (`dirs::home_dir()/.hoka-s3-finder/sso-token.json`)
  - `async fn start_login(api:&dyn SsoApi, start_url:&str, now_ms:i64) -> Result<PendingLogin, AppError>`
  - `async fn finish_login<S, F>(api:&dyn SsoApi, p:&PendingLogin, path:&Path, sleep:S, now:F) -> Result<SsoToken, AppError>` (`sleep: Fn(u64 /*ms*/) -> Future`, `now: Fn() -> i64`)
  - `fn read_token(path:&Path, now_ms:i64) -> Result<SsoToken, AppError>`
  - `struct RoleCache { cached: tokio::sync::Mutex<Option<RoleCredentials>> }` with `async fn get(&self, api:&dyn SsoApi, path:&Path, account_id:&str, role_name:&str) -> Result<RoleCredentials, AppError>` and `async fn clear(&self)`

- [ ] **Step 1: 테스트(`sso.test.ts` 8개 옮김 + Review Focus 2개).** 가짜 `SsoApi`는 메서드별 응답 큐(마지막 응답 반복)와 호출 기록. 토큰 파일은 `tempfile::tempdir()/dir/sso-token.json`(디렉터리가 없어도 만든다). 필수 단언:
  - `start_login`: user_code `ABCD-EFGH`, interval 5, 두 번째 호출의 start_url 기록. 빈 시작 URL → `Op`, 호출 0번.
  - `finish_login`: Pending → SlowDown → 성공이면 sleep 기록 `[5000, 10000]`, 파일 JSON == 반환 토큰. `AccessDeniedException`·`ExpiredTokenException` → `Op`. now ≥ expires_at → `Op`.
  - `read_token`: 없음·만료(`expires_in 60`, now 60_000)·깨진 JSON → `LoginRequired`, now 59_000이면 `t`.
  - `RoleCache::get`: 두 번 불러도 `get_role_credentials` 1번, 인자 `("t","1","r")`. `UnauthorizedException` → `LoginRequired`.
  - `reads_token_written_by_electron`: 파일에 `{"accessToken":"t","expiresAt":"2099-01-01T00:00:00.000Z"}`를 직접 쓰고 `read_token` 성공.
  - `relogin_clears_cached_credentials`: get → clear → get이면 `get_role_credentials` 2번.
- [ ] **Step 2: 실패 확인 → 구현 → 통과.** 문구: `SSO 시작 URL이 설정되지 않았습니다`, `로그인 시간이 지났습니다. 다시 로그인하세요`, `브라우저에서 로그인을 거부했습니다`. `expires_at`은 `expires_in`을 더한 시각의 Task 3 `iso_millis`와 같은 꼴. 캐시는 만료 5분 전까지 재사용. 유닉스에선 `DirBuilderExt::mode(0o700)`, `OpenOptionsExt::mode(0o600)`.
- [ ] **Step 3: Commit** `feat: SSO 기기 인증과 역할 자격 증명을 Rust로 이전`

### Task 5: Tauri 명령 7개 (commands.rs, lib.rs)

**Files:** Create `src-tauri/src/commands.rs`; Modify `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Task 1~4 전부
- Produces (화면이 `invoke`로 부르는 이름과 인자; 인자 이름은 Tauri 기본대로 JS에서 camelCase):
  - `list_items(bucket: String) -> Value` / data `S3Item[]`
  - `get_preview(bucket: String, key: String) -> Value` / data `{ kind: "image"|"text"|"other", url, contentType, size, lastModified, text: string|null }`
  - `rename_entry(bucket, from, to) -> Value` / data `number`
  - `delete_entry(bucket, key) -> Value` / data `number`
  - `start_login() -> Value` / data `{ userCode, verificationUriComplete }`
  - `finish_login() -> Value` / data `null`
  - `download_object(bucket: String, key: String, path: String) -> Value` / data `null`
  - `struct AppState { sso: Arc<dyn SsoApi>, roles: RoleCache, pending: Mutex<Option<PendingLogin>>, s3_config_base: aws_config::SdkConfig }`
  - `async fn s3_client(state:&AppState) -> Result<aws_sdk_s3::Client, AppError>`: 디버그 빌드에 `S3_FINDER_DEV_PROFILE`이 있으면 그 프로필로, 아니면 `roles.get(...)`으로 받은 자격 증명을 넣은 클라이언트(리전 `CONFIG.region`). 로그인 필요는 여기서 `LoginRequired`로 바로 드러난다.
  - `async fn write_stream_to(path:&Path, body: impl AsyncRead + Unpin) -> Result<(), AppError>`: 실패하면 파일을 지우고 오류를 돌려준다.
  - `fn preview_kind(key:&str) -> &'static str`: `view.ts`의 `previewKind`와 같은 확장자 목록(IMAGE `jpg jpeg png gif webp`, TEXT `txt csv json xml log svg html`, 소문자 비교)

- [ ] **Step 1: 테스트**

```rust
#[tokio::test] async fn failed_download_removes_partial_file() {
    let dir = tempfile::tempdir().unwrap(); let p = dir.path().join("x.bin");
    // 앞 몇 바이트를 준 뒤 io::Error를 내는 AsyncRead
    assert!(write_stream_to(&p, failing_reader()).await.is_err());
    assert!(!p.exists());
}
#[tokio::test] async fn download_writes_all_bytes() { /* 성공 reader → 파일 내용 일치 */ }
#[test] fn preview_kind_matches_view_ts() {
    assert_eq!(preview_kind("a/B.PNG"), "image"); assert_eq!(preview_kind("a.json"), "text"); assert_eq!(preview_kind("a.zip"), "other");
}
#[tokio::test] async fn finish_login_without_start() {
    // pending이 None인 AppState(가짜 SsoApi)로 finish → Op("로그인을 다시 시작하세요")
}
```

- [ ] **Step 2: 실패 확인 → 구현 → 통과.** 각 명령은 `respond(result, context)`로 끝난다. context 문자열은 지금 `actions.ts`와 같다: `목록`, `미리보기 {key}`, `이름 바꾸기 {from} → {to}`, `삭제 {key}`, `로그인`, 새로 `내려받기 {key}`. `finish_login`은 pending을 꺼내(take) 끝나면 성공·실패와 상관없이 비우고, 성공하면 `roles.clear()`. 미리보기 텍스트는 `Range: bytes=0-102399`. `lib.rs`는 dialog·opener 플러그인과 상태를 등록한다.
- [ ] **Step 3: `cargo test`, `cargo clippy -- -D warnings` 통과.**
- [ ] **Step 4: Commit** `feat: S3·로그인·내려받기 Tauri 명령 추가`

### Task 6: 화면을 Tauri 명령으로 전환

**Files:**
- Modify: `src/app/actions.ts`(전체 교체), `src/app/detail-panel.tsx:96-101`, `src/app/explorer.tsx:205,307`, `src/lib/view.ts`, `src/lib/buckets.ts`, `src/app/layout.tsx:5`(주석의 Electron), `next.config.ts`, `package.json`
- Delete: `src/lib/{s3-ops,s3-store,sso,errors,local-host,test-sender}.ts`와 각 `.test.ts`

**Interfaces:**
- Consumes: Task 5 명령 이름·data 모양
- Produces: `actions.ts`가 지금 이름 그대로 `listItems`, `getPreview`, `renameAction`, `deleteAction`, `startLoginAction`, `finishLoginAction`과 새 `downloadAction(bucket, key, path)`를 내보낸다. `ActionResult<T>`, `Preview`(`downloadUrl` 없음) 타입도 여기.

- [ ] **Step 1:** `S3Item` 타입과 `MAX_FOLDER_OBJECTS`를 `src/lib/view.ts`로 옮기고 import를 고친다. `buckets.ts`는 `Bucket` 타입만 남긴다(`getBucket`은 Rust로 감).
- [ ] **Step 2:** `actions.ts`를 `invoke<ActionResult<T>>('list_items', { bucket })` 꼴의 래퍼로 바꾼다(`'use server'` 제거).
- [ ] **Step 3: 내려받기 버튼.** `detail-panel.tsx`의 `<a href={preview.downloadUrl}>`를 버튼으로: `save({ defaultPath: entry.name })`(`@tauri-apps/plugin-dialog`), `null`이면 아무것도 안 함, 아니면 `downloadAction` 후 성공 시 `onToast('내려받았습니다')`, 실패 시 `onToast(r.message)`. 받는 동안 버튼 비활성 + 문구 `내려받는 중…`. `preview`가 없어도 내려받기는 가능하다(미리보기 실패와 무관).
- [ ] **Step 4: 로그인 링크.** `explorer.tsx:307`의 링크는 `onClick`에서 `preventDefault` 후 `openUrl(code.verificationUriComplete)`(`@tauri-apps/plugin-opener`). `explorer.tsx:205`의 `· 127.0.0.1`은 지운다(서버가 없어 사실이 아님).
- [ ] **Step 5:** `next.config.ts`: `output: 'export'`, `images: { unoptimized: true }`. 정적 내보내기와 충돌하는 실험 옵션(`cacheComponents`, `partialPrefetching`, `agentFeedback`)은 빌드가 실패하면 끈다. AWS JS SDK 4개 의존성 제거. `scripts.test`는 그대로(`view.test.ts`만 남음).
- [ ] **Step 6: 확인.** `pnpm test`, `pnpm lint`, `pnpm exec tsc --noEmit`, `pnpm build`(→ `out/index.html` 생성) 모두 통과.
- [ ] **Step 7: 실제 동작 확인(사용자와 함께).** `pnpm tauri dev` → 로그인(기본 브라우저가 열림) → 목록 → 이미지·텍스트 미리보기 → 내려받기(저장 창, 취소, 저장) → `hoka-qd-contents/_s3-finder-smoke/` 안에서만 이름 바꾸기·삭제 → 읽기 전용 버킷에서 버튼 숨김. 실제 S3 쓰기는 `_s3-finder-smoke/` 밖에서 하지 않는다.
- [ ] **Step 8: Commit** `feat: 화면을 Tauri 명령으로 전환하고 앱 안 저장 내려받기 추가`

### Task 7: Electron 제거, 릴리즈 빌드, 문서

**Files:**
- Delete: `electron/`, `electron-builder.yml`
- Modify: `package.json`(`main`, `electron`, `electron-builder` 제거, `build:app` → `tauri build`), `pnpm-workspace.yaml`(`electron-winstaller` 줄과 Electron 주석 제거; `nodeLinker`는 남김), `eslint.config.mjs`(`dist/**` 주석·항목 → `src-tauri/target/**`), `.github/workflows/release.yml`, `README.md`, `okf/projects/hoka-s3-finder.md`, `okf/index.md`, `okf/log.md`

- [ ] **Step 1:** Electron 파일·의존성 제거, `pnpm install`로 lockfile 갱신.
- [ ] **Step 2: release.yml.** check 잡은 그대로. build 잡: `dtolnay/rust-toolchain@stable` 추가, `pnpm test` 다음에 `pnpm test:rust`, 빌드는 `pnpm build:app`(CSC 환경 변수 제거), 산출물 `src-tauri/target/release/bundle/nsis/*.exe`, `src-tauri/target/release/bundle/dmg/*.dmg`. 맨 위 주석은 그대로 둔다(윈도우 x64·맥 arm64).
- [ ] **Step 3: 로컬 빌드 확인.** `pnpm build:app` → NSIS `.exe` 생성, 설치 후 실행해 창이 뜨고 로그인 배너나 목록이 보임.
- [ ] **Step 4: 문서.** README의 요구 사항·실행 방법을 Rust 설치 + `pnpm tauri dev`/`pnpm build:app`으로, okf 문서의 "Electron으로 배포", "127.0.0.1에서만 연다" 설명을 Tauri 구조로 고친다. 릴리즈 규칙은 docs에만 둔다(okf에 쓰지 않음).
- [ ] **Step 5:** `pnpm test`, `pnpm test:rust`, `pnpm lint` 통과.
- [ ] **Step 6: Commit** `chore: Electron 패키징을 Tauri 빌드로 교체` (문서는 `docs: Tauri 전환에 맞춰 실행 방법과 프로젝트 문서 갱신`로 따로)
