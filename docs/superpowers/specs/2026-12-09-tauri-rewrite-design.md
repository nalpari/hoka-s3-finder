# Tauri + Rust 전환 설계 (2026-12-09)

Electron으로 감싼 hoka-s3-finder를 Tauri로 다시 감싼다. Node 서버(Next 서버 액션)가 하던 S3·SSO 일을 Rust(Tauri 명령)로 다시 쓰고, 화면은 정적 파일로 내보내 Tauri 창에 띄운다. 기능·화면·안전장치는 기존 설계(`2026-12-04-s3-explorer-design.md`)와 같다. 바뀌는 것은 실행 형태뿐이다.

## 방식 선택

| 방식 | 장점 | 단점 | 결정 |
|---|---|---|---|
| Node 실행 파일을 사이드카로 실어 Next 서버 그대로 | 코드 거의 그대로 | 앱 크기가 크게 안 줄고 Node 동봉·서버 관리가 남음 | 안 함 |
| 화면(웹뷰)에서 AWS SDK 직접 호출 | Rust 거의 없음 | S3·SSO 엔드포인트 CORS, 토큰·client secret이 웹뷰에 노출 | 안 함 |
| **서버 쪽을 Rust로 재작성, 화면은 정적 내보내기** | 가볍고 Node 없음, 자격 증명이 Rust 안에만 | 서버 로직(약 300줄)과 테스트를 Rust로 옮겨야 함 | **사용자 선택** |

## 목표

- 사용자는 지금처럼 앱만 받아 실행하고 앱 안에서 SSO 로그인 → 목록·미리보기·이름 바꾸기·삭제.
- 같은 안전장치: 읽기 전용 버킷 거부, 이름 바꾸기 순서(검사 → 전부 복사 → 원본 삭제)와 실패 시 정리·메시지, 폴더 1,000개 제한, 로그인 만료 배너.
- 윈도우(x64)·맥(arm64) 빌드, 태그 푸시 릴리즈 흐름 유지(서명 없음).

## 하지 않는 것

- 기능 추가·화면 변경 없음. 화면 React 컴포넌트는 그대로 쓴다.
- 토큰 자동 연장, 자동 업데이트, 코드 서명 없음(기존과 같음).
- Electron 버전과 나란히 유지하지 않는다. Electron 코드는 지운다(git 기록에 남는다).

## 구조

```
src/            화면(Next.js, output: 'export'로 정적 내보내기)
  app/actions.ts   서버 액션 → Tauri invoke 얇은 래퍼(같은 함수 이름·같은 ActionResult 모양)
  lib/view.ts      화면 순수 함수(그대로, TS 테스트 유지)
src-tauri/      Rust
  src/config.rs    설정 읽기
  src/ops.rs       renameEntry·deleteEntry (Store 트레이트에 대해, 가짜 Store로 테스트)
  src/store.rs     aws-sdk-s3로 Store 구현(list 페이지 끝까지, exists, copy, remove 1,000개씩)
  src/sso.rs       기기 인증 시작·완료, 토큰 파일 읽기/쓰기, 역할 자격 증명(만료 5분 전까지 재사용)
  src/errors.rs    오류 → { ok:false, message, auth } (toFailure와 같은 규칙·문구)
  src/lib.rs       Tauri 명령 6개 + 상태(S3 클라이언트, 진행 중 로그인)
config.json     설정 한 곳(TS는 import, Rust는 include_str!로 빌드 때 넣는다)
```

- **명령 7개**: `list_items`, `get_preview`, `rename_entry`, `delete_entry`, `start_login`, `finish_login`은 인자·반환이 지금 서버 액션과 같다. 그래서 `explorer.tsx`·`entry-dialogs.tsx`는 import 경로 외에는 안 바뀐다. 새로 `download_object(bucket, key, path)`가 생긴다(아래 내려받기).
- **내려받기(사용자 결정)**: "내려받기"를 누르면 앱 안에서 저장 대화상자(Tauri dialog 플러그인 `save`, 기본 파일 이름은 key의 마지막 부분)를 띄우고, 고른 경로에 Rust가 S3 객체를 받아 저장한다. 큰 파일도 메모리에 다 올리지 않게 스트림으로 쓴다. 취소하면 아무 일도 없다. 실패하면 다른 명령과 같은 `{ ok:false, message }`를 상세 패널에 보여 주고, 중간까지 쓴 파일은 지운다. 이 때문에 `detail-panel.tsx`의 내려받기 링크(`<a href={downloadUrl}>`)는 버튼으로 바뀌고, `Preview.downloadUrl`은 필요 없어져 뺀다.
- **설정**: `src/config.ts`의 값을 `config.json`으로 옮긴다. 화면과 Rust가 같은 파일을 읽어 두 벌로 갈라지지 않게. 다른 프로젝트용 빌드는 여전히 이 파일 하나만 바꾼다.
- **토큰**: 같은 경로 `~/.hoka-s3-finder/sso-token.json`, 같은 JSON 모양 `{accessToken, expiresAt}`. Electron 버전 사용자는 다시 로그인하지 않아도 된다. 유닉스에선 디렉터리 0700, 파일 0600. client secret·device code는 Rust 상태에만 둔다.
- **미리보기**: 미리 서명된 URL(5분)은 Rust가 만든다. 이미지는 `<img src>`로 S3에서 바로, 텍스트 앞 100KB는 Rust가 읽어 넘긴다. 로그인의 "브라우저에서 열기"(`target="_blank"` 링크)는 Electron 때처럼 기본 브라우저로 연다(Tauri opener). 앱 창이 외부 주소로 넘어가지 않게 한다.
- **오류 문구**: `errors.ts`·`s3-ops.ts`·`sso.ts`의 한국어 메시지를 그대로 옮긴다. 로그인 필요 판정(`LoginRequired`, `UnauthorizedException`, `ExpiredToken`, `ExpiredTokenException`)과 `AccessDenied` 처리도 같다.
- **개발용 프로필 접속**: `S3_FINDER_DEV_PROFILE` 환경 변수는 디버그 빌드(`cargo tauri dev`)에서만 읽는다. 배포 빌드는 무시한다.
- **없어지는 것**: `electron/`, `electron`·`electron-builder` 의존성, `local-host.ts`(DNS 리바인딩 방어: HTTP 서버가 없어져 필요 없음), AWS JS SDK 의존성, `output: 'standalone'`.

## 테스트

- `s3-ops.test.ts`·`sso.test.ts`·`errors.test.ts`의 경우를 Rust 단위 테스트로 옮긴다(가짜 Store, 가짜 OIDC/SSO 응답). 옮긴 뒤 TS 쪽 원본과 테스트는 지운다.
- `view.test.ts`는 TS로 남는다.
- CI·릴리즈: `pnpm test` + `cargo test`.

## 빌드·릴리즈

- `pnpm tauri dev`(개발), `pnpm tauri build`(배포). 윈도우 NSIS `.exe`, 맥 `.dmg`.
- `release.yml`은 check 잡(태그=버전, release 브랜치 포함)을 그대로 두고, build 잡에 Rust 설치를 더하고 `pnpm build:app`을 Tauri 빌드로 바꾼다. 산출물 경로는 `src-tauri/target/release/bundle/**`.
- 버전은 `package.json` 하나가 기준(`tauri.conf.json`은 package.json 버전을 따르게).
- 앱 이름 "HOKA S3 Finder"와 identifier `com.hoka.s3-finder`는 Electron판과 같게 둔다. Electron판은 GitHub Release로 나간 적이 없어(2026-12-09 확인) 이전 설치를 지우는 설치 훅은 넣지 않는다.

## 개발 환경

- 이 PC에 Rust가 없다. rustup(+ 윈도우 MSVC 빌드 도구, WebView2는 윈도우 11 기본 포함) 설치가 먼저 필요하다. 설치는 사용자 확인 뒤에 한다.

## 빌더에게 맡기는 것

- 크레이트 버전, Tauri 플러그인 구성, 창 크기(기존 1440×900 유지).
- Next 정적 내보내기와 `cacheComponents`·`partialPrefetching` 같은 실험 옵션이 충돌하면 끈다(서버 없는 앱이라 쓸모 없음).
- CSP: S3 이미지 URL(`https://*.amazonaws.com`, 버킷 공개 URL)만 허용.
