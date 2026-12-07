---
type: Project
title: hoka-s3-finder
description: S3 버킷의 파일을 찾고 미리 보고 이름을 바꾸고 지우는 탐색기. Next.js로 만들고 Electron 데스크톱 앱으로 배포한다. 기본 설정은 HOKA QA/개발 버킷 두 개.
tags: [s3, nextjs, frontend, sso]
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-07T00:00:00Z }
sources:
  - id: next-config
    resource: ../../next.config.ts
    title: Next.js 설정
  - id: package
    resource: ../../package.json
    title: package.json
  - id: config
    resource: ../../src/config.ts
    title: 버킷·SSO 설정
  - id: s3-ops
    resource: ../../src/lib/s3-ops.ts
    title: 이름 바꾸기·삭제 안전장치
  - id: sso
    resource: ../../src/lib/sso.ts
    title: 앱 안 SSO 로그인
  - id: actions
    resource: ../../src/app/actions.ts
    title: 서버 액션
  - id: spec
    resource: ../../docs/superpowers/specs/2026-12-04-s3-explorer-design.md
    title: 설계 문서
---

# 개요

S3 버킷의 파일을 찾고, 미리 보고, 이름을 바꾸고, 지우는 탐색기다. 사용자는 맥(애플 실리콘)·윈도우 개발자이고, 앱만 받아 실행한다[^spec].

- Next.js 16.5 (App Router, `src/app`), React 19.3, TypeScript. 화면 CSS는 디자인 시안 `docs/design/s3-explorer.html`을 그대로 옮긴 `src/app/globals.css`(Tailwind 유틸리티는 쓰지 않는다)[^package]
- React Compiler, `cacheComponents`, `partialPrefetching` 활성[^next-config]
- 패키지 매니저: pnpm 12.16.1 (`packageManager`)[^package]

# 현재 상태

Next.js 앱의 기능(목록·검색·미리보기·이름 바꾸기·삭제·앱 안 로그인)은 구현돼 있다. HOKA SSO 시작 URL·SSO 리전을 아직 받지 못해 `src/config.ts`의 `sso.startUrl`·`sso.region`이 비어 있고, 실제 S3 연결 확인과 Electron 패키징·릴리즈 빌드는 남아 있다(구현 계획 `docs/superpowers/plans/2026-12-04-s3-explorer.md` Task 4 Step 4·5, Task 6·7)[^config].

# 실행 전제

- **로그인은 앱 안에서 한다.** "로그인" → 확인 코드와 "브라우저에서 열기" → 본인 회사 계정으로 승인. AWS SSO 기기 인증(AWS CLI와 같은 방식)이다. AWS CLI·`aws configure sso`·`~/.aws`는 쓰지 않는다[^sso].
- 받은 SSO 토큰은 `~/.hoka-s3-finder/sso-token.json`(본인만 읽기)에 둔다. 역할 자격 증명은 이 토큰으로 그때그때 받는다. 토큰 자동 연장은 없어 보통 8~12시간마다 다시 로그인한다[^sso].
- Next 서버는 `127.0.0.1`에서만 연다(`pnpm dev`·`pnpm start`가 `-H 127.0.0.1`). 같은 네트워크의 다른 사람이 내 자격 증명으로 지우지 못하게 하려는 것이다[^package].
- SSO 접속 정보·리전·버킷은 `src/config.ts` 한 파일에만 있다. 다른 프로젝트용 빌드는 이 파일만 바꿔 다시 빌드한다(앱 안 설정 화면 없음)[^config].

# 버킷 (HOKA 기본값)

계정 `874927897637`, SSO 역할 `3Top-CustomAccess`, 리전 `ap-northeast-2`[^config].

| 버킷 | 쓰기 | 공개 URL |
|---|---|---|
| `hoka-qd-contents` | 가능 | `https://hoka-qd-contents.innoplecloud.net/<key>` |
| `hoka-qd-interface-data` | 읽기만 | 없음 |

`writable`을 적지 않은 버킷은 읽기 전용이다. 읽기 전용은 앱 코드에서만 강제한다(버튼 숨김 + 서버 함수 입구에서 거부)[^s3-ops].

# 안전장치

두 버킷 모두 버전 관리가 꺼져 있어 **삭제는 되돌릴 수 없고**, FO/BO DB에 저장된 key·url 참조가 깨질 수 있다. 그래서 이름 바꾸기·삭제는 다음을 지킨다[^s3-ops].

- 이름 바꾸기 = 전부 복사한 뒤에야 원본 삭제. 복사 중 실패하면 만든 복사본만 지우고 원본은 그대로.
- 원본 삭제가 일부만 실패하면 복사본은 두고 남은 원본 key를 알린다(원래 위치를 다시 삭제해 정리).
- 대상 key가 이미 있으면 덮어쓰지 않고 작업 전체를 거부한다. 폴더를 자기 하위로 옮기기도 거부한다.
- 폴더 작업은 한 번에 1,000개(`MAX_FOLDER_OBJECTS`)까지.
- 삭제는 경로 전체를 직접 입력해야 실행된다.

S3에는 폴더가 없다. 폴더 = `/`로 끝나는 key 접두어이고, 폴더 표식 객체(`/`로 끝나는 0바이트 key)도 함께 옮기고 지운다.

# 파일 구조

| 파일 | 책임 |
|---|---|
| `src/config.ts` | SSO 접속 정보·리전·버킷 목록 |
| `src/lib/s3-ops.ts` | `Store` 인터페이스, `renameEntry`·`deleteEntry`(안전장치 전부) |
| `src/lib/s3-store.ts` | AWS SDK로 `Store` 구현 |
| `src/lib/sso.ts` | SSO 기기 인증, 토큰 파일, 역할 자격 증명 |
| `src/lib/errors.ts` | 예외 → 화면 메시지(`auth`면 로그인 배너) |
| `src/lib/view.ts` | 폴더 보기·검색·정렬·표시 형식(화면과 서버 공용) |
| `src/app/actions.ts` | 서버 액션(목록·미리보기·이름 바꾸기·삭제·로그인 시작/완료). 오류는 던지지 않고 결과 값으로 돌려준다[^actions] |
| `src/app/explorer.tsx` 외 | 화면(`detail-panel.tsx`, `entry-dialogs.tsx`) |

# 명령

```bash
pnpm install
pnpm dev     # http://127.0.0.1:3000
pnpm test    # node --test, 가짜 S3·SSO로 로직 검사
pnpm build
pnpm lint
```

[^next-config]: next.config.ts
[^package]: package.json
[^config]: src/config.ts
[^s3-ops]: src/lib/s3-ops.ts
[^sso]: src/lib/sso.ts
[^actions]: src/app/actions.ts
[^spec]: docs/superpowers/specs/2026-12-04-s3-explorer-design.md
