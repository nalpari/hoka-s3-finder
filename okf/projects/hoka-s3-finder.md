---
type: Project
title: hoka-s3-finder
description: S3 버킷의 파일을 찾고 미리 보고 이름을 바꾸고 지우는 탐색기. Next.js 화면과 Rust 백엔드로 만든 Tauri 데스크톱 앱이다. 기본 설정은 HOKA QD(QA 겸용) 버킷이고, 상단에서 PRD 버킷으로 바꿀 수 있다.
tags: [s3, nextjs, tauri, rust, sso]
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-16T00:00:00Z }
sources:
  - id: next-config
    resource: ../../next.config.ts
    title: Next.js 설정
  - id: package
    resource: ../../package.json
    title: package.json
  - id: config
    resource: ../../config.json
    title: 버킷·SSO 설정
  - id: commands
    resource: ../../src-tauri/src/commands.rs
    title: Tauri 명령(미리보기·내려받기·로그인)
  - id: tauri-conf
    resource: ../../src-tauri/tauri.conf.json
    title: Tauri 설정(CSP·업데이트 공개 키)
  - id: theme
    resource: ../../src/lib/theme.ts
    title: 테마 저장·적용
  - id: update
    resource: ../../src-tauri/src/update.rs
    title: 켤 때·수동 업데이트 확인
  - id: s3-ops
    resource: ../../src-tauri/src/ops.rs
    title: 이름 바꾸기·삭제 안전장치
  - id: sso
    resource: ../../src-tauri/src/sso.rs
    title: 앱 안 SSO 로그인
  - id: keys
    resource: ../../src-tauri/src/keys.rs
    title: 액세스 키 보관(OS 보안 저장소)
  - id: login
    resource: ../../src/app/login.tsx
    title: 로그인 폼(SSO·액세스 키)
  - id: actions
    resource: ../../src/app/actions.ts
    title: Tauri 명령 호출 래퍼
  - id: spec
    resource: ../../docs/superpowers/specs/2026-12-04-s3-explorer-design.md
    title: 설계 문서
---

# 개요

S3 버킷의 파일을 찾고, 미리 보고, 이름을 바꾸고, 지우는 탐색기다. 사용자는 맥(애플 실리콘)·윈도우 개발자이고, 앱만 받아 실행한다[^spec].

- Next.js 16.5 (App Router, `src/app`), React 19.3, TypeScript. 화면 CSS는 디자인 시안 `docs/design/s3-explorer.html`을 그대로 옮긴 `src/app/globals.css`(Tailwind 유틸리티는 쓰지 않는다)[^package]
- 정적 내보내기(`output: "export"`), React Compiler, `experimental.agentFeedback` 활성[^next-config]
- 패키지 매니저: pnpm 12.16.1 (`packageManager`)[^package]

# 현재 상태

Tauri 앱(Next 정적 화면 + Rust 명령)의 기능(목록·검색·미리보기·크게 보기·이름 바꾸기·삭제·폴더 만들기·끌어다 놓아 올리기·내려받기·앱 안 로그인)은 구현돼 있다. HOKA SSO 시작 URL·리전도 `config.json`에 들어 있다[^config]. 남은 것은 본인 계정으로 실제 SSO 로그인·S3 작업 확인(쓰기는 `hoka-qd-contents/_s3-finder-smoke/` 안에서만)과, 맥 dmg 빌드·릴리즈 워크플로 실제 실행이다.

# 실행 전제

- **로그인은 앱 안에서 한다.** "로그인" → 확인 코드와 "브라우저에서 열기" → 본인 회사 계정으로 승인. AWS SSO 기기 인증(AWS CLI와 같은 방식)이다. AWS CLI·`aws configure sso`·`~/.aws`는 쓰지 않는다[^sso].
- 받은 SSO 토큰은 `~/.hoka-s3-finder/sso-token.json`(본인만 읽기)에 둔다. 역할 자격 증명은 이 토큰으로 그때그때 받는다. 토큰 자동 연장은 없어 보통 8~12시간마다 다시 로그인한다[^sso].
- 화면은 정적으로 빌드(`out/`)해 Tauri 창에 담고, S3·SSO는 Rust 명령(`src-tauri/src`)이 처리한다. 열린 서버 포트가 없어 같은 네트워크의 다른 사람이 내 자격 증명으로 지울 수 없다. 개발 중에만 화면 서버가 `127.0.0.1:3000`에 뜬다[^package]. 이 주소를 일반 브라우저로 열면 Rust 쪽이 없어 S3를 못 다루므로, 화면은 `isTauri()`로 Tauri 호출을 막고 "데스크톱 앱에서만 쓸 수 있습니다" 배너만 띄운다(`getCurrentWindow()`는 브라우저에서 즉시 던지므로 반드시 먼저 확인한다)[^actions][^theme].
- SSO 접속 정보·리전·버킷은 루트 `config.json` 한 파일에만 있다. 화면(`src/config.ts`가 읽어 타입을 붙인다)과 Rust(빌드 때 `include_str!`로 넣는다)가 같이 읽는다. 다른 프로젝트용 빌드는 이 파일만 바꿔 다시 빌드한다(앱 안 설정 화면 없음)[^config].
- "브라우저에서 열기"는 기본 브라우저로 연다. 열 수 있는 주소는 `src-tauri/capabilities/default.json`에서 AWS 로그인 주소(`*.amazonaws.com`, `*.awsapps.com`, `*.app.aws`)로만 제한한다.
- 개발 빌드(`pnpm tauri dev`)에서만 `S3_FINDER_DEV_PROFILE=<~/.aws 프로필>`을 주면 SSO 대신 그 프로필로 붙는다. 배포 빌드는 이 값을 무시하고 `~/.aws`를 읽지 않는다[^commands].
- **설정 창**(상단 바 오른쪽 톱니바퀴): 왼쪽 탭 **화면**(테마: 시스템 설정·라이트·다크, 기본은 시스템 설정), **계정**(로그인·로그아웃), **정보**(현재 버전·업데이트 확인). 열 때는 항상 화면 탭이다. 톱니바퀴 바로 왼쪽의 해/달 버튼은 지금 보이는 테마의 반대(라이트↔다크)로 바꿔 저장한다. 누르면 "시스템 설정"에서 벗어나고, 되돌리려면 화면 탭에서 시스템 설정을 고른다. 아이콘은 CSS가 지금 테마에 맞춰 해·달 중 하나만 보인다[^theme]. 테마는 이 PC의 웹뷰 저장소(`localStorage`의 `theme`)에만 두고, 첫 그리기 전에 `layout.tsx`의 부트 스크립트가 `<html data-theme>`로 넣는다. 다크 색은 Orca 다크(무채색 단계와 반투명 흰 테두리)를 따르고 강조색만 밝은 청록이다. 색은 모두 `globals.css`의 변수에 있고, 다크 값 블록은 "다크 선택"과 "시스템이 다크"용으로 두 번 적혀 있어 함께 고쳐야 한다[^theme].
- **액세스 키 로그인**: 로그인 폼(메인 배너와 설정 계정 탭 공용)에서 SSO와 액세스 키 중 고른다. 마지막에 고른 방식은 웹뷰 `localStorage`의 `loginMethod`에 둔다[^login]. Access Key ID·Secret Access Key(세션 토큰 없음)를 받아 `ListBuckets`로 키의 버킷 목록을 읽고, 버킷이 하나라도 있을 때만 OS 보안 저장소(윈도우 자격 증명 관리자·맥 키체인, 서비스 `com.hoka.s3-finder`)에 저장한다. 틀린 키·목록 권한(`s3:ListAllMyBuckets`) 없음은 한 안내로 묶고, 빈 목록도 로그인을 막는다[^keys][^commands].
- 키 로그인 중에는 `config.json` 버킷 대신 키로 찾은 버킷만 쓴다. 버킷마다 `ListBuckets` 응답의 리전으로 접속하고(`max_buckets`를 넣어야 리전이 온다), 쓰기는 앱에서 막지 않고 IAM에 맡긴다(버킷 옆 표시는 "IAM 권한에 따름"). 화면은 `key_account` 명령으로 목록을 새로고침마다 다시 읽고, 읽는 사이 키가 바뀌었으면 늦게 온 목록은 버린다. 목록 읽기가 실패하면 예전 버킷의 파일을 화면에 남기지 않는다[^commands].
- 한 번에 한 방식만 쓴다. 키로 로그인하면 SSO 토큰을 폐기·삭제하고, SSO로 로그인하거나 로그아웃하면 저장된 키를 지운다. SSO 승인을 기다리는 사이 키로 로그인하거나 로그아웃했으면, 늦게 온 승인은 버려 그 키를 지우지 않는다. 키가 있으면 S3 접속에 SSO 대신 키를 쓰고, 상단 바에는 `액세스 키 ····끝4자리 · 지금 버킷 리전`이 나온다. 저장된 키가 폐기되면(`InvalidAccessKeyId`·`SignatureDoesNotMatch`) 로그인 배너가 다시 뜬다[^commands].
- **로그아웃**: 확인한 뒤 AWS에 SSO 토큰 폐기(`sso:Logout`)를 요청하고, 실패해도(오프라인·만료) 토큰 파일을 지우고 역할 자격 증명 캐시를 비운다. 브라우저의 AWS 포털 로그인은 앱이 지우지 못해 바로 다시 로그인하면 승인만으로 될 수 있다. 로그인한 기기 목록·원격 로그아웃은 사용자 API가 없어 AWS 관리자 콘솔에서만 된다[^sso].
- **자동 업데이트**: 배포 빌드는 켤 때 GitHub Releases의 `latest.json`을 보고, 새 버전이 있으면 "업데이트 / 나중에"를 묻는다. 수락하면 받아서 설치하고 다시 시작한다. 업데이트 파일은 Tauri 서명 키로 검증하고(공개 키는 `tauri.conf.json`의 `plugins.updater`), 켤 때 확인 실패는 앱 사용을 막지 않고 조용히 넘어가며, 수락한 뒤 받기·설치가 실패하면 "업데이트 실패" 창으로 알린다. 개발 빌드는 켤 때 확인하지 않는다[^update][^tauri-conf].
- **수동 업데이트**(DEV-33): 설정 → 정보 탭의 [업데이트 확인]. 확인 중엔 회전 표시와 함께 잠기고, 최신이면 "최신 버전입니다", 새 버전이면 버튼이 [지금 업데이트]로 바뀌어 누르면 받는 비율(%)을 보여 준 뒤 설치하고 다시 시작한다. 실패는 버튼 옆에 이유와 함께 보인다. 받는 중엔 창 닫기·ESC·로그아웃을 막고, 파일을 올리는 중이면 업데이트를 막는다. 켤 때 확인과 수동 확인·설치는 한 번에 하나만 돈다("이미 확인 중입니다"). 창을 다시 열면 처음 상태다[^update].
- 윈도우 설치 프로그램은 설치 전에 Restart Manager로 `app.exe`를 쥔 프로세스를 찾고, 닫을 수 없는 프로세스가 있으면 "Insufficient permissions to close"로 멈춘다. 회사 PC의 McAfee(Framework Host)가 앱을 켜고 끈 직후 `app.exe`를 읽기로 쥐어 업데이트가 막혔다. 그래서 설치 훅(`src-tauri/windows/hooks.nsh`)이 앱 안 업데이트(`/UPDATE`)일 때만 기존 exe를 `app.exe.<시각>.old`로 옮겨 검사를 통과시키고, 설치 뒤 지운다(못 지우면 다음 업데이트 때. 사용자별 설치라 재부팅 삭제 예약은 못 한다). 새 exe를 못 쓰고 설치가 실패하면 `.onInstFailed`가 옮긴 exe를 되돌린다. 직접 실행한 설치·삭제는 원래 검사를 그대로 거친다[^tauri-conf].

# 버킷 (HOKA 기본값)

환경 두 개(`config.json`의 `envs`, 첫 환경이 기본). SSO 역할은 둘 다 `3Top-CustomAccess`, 리전 `ap-northeast-2`[^config]. QA는 따로 없고 QD 버킷을 같이 쓴다.

| 환경 | 계정 | 버킷 | 쓰기 | 공개 URL |
|---|---|---|---|---|
| QD | `874927897637` | `hoka-qd-contents` | 가능 | `https://hoka-qd-contents.innoplecloud.net/<key>` |
| QD | | `hoka-qd-interface-data` | 읽기만 | 없음 |
| PRD | `520183116823` | `hoka-prd-contents` | 가능 | 없음(주소 모름) |
| PRD | | `hoka-prd-interface-data` | 읽기만 | 없음 |
| PRD | | `hoka-stg-contents` | 가능 | 없음(주소 모름) |

- **환경 전환**: 상단 바 `QD | PRD`(SSO일 때만, 키 로그인인지 처음 확인한 뒤에 보인다). 켤 때와 로그아웃한 뒤에는 QD이고 고른 환경은 저장하지 않는다. 파일을 올리는 중에는 잠기고, 바꾸면 이전 오류 줄을 지운다. 다시 로그인하지 않는다: Rust가 버킷 이름으로 그 버킷이 있는 계정을 찾고(버킷 이름은 AWS 전체에서 하나뿐), 그 계정의 역할 자격 증명을 계정별로 캐시해 쓴다[^commands].
- **PRD 테마**: PRD로 바꾸면 `<html data-env="prd">`가 붙고 `globals.css` 맨 끝 블록이 색 변수를 Oracle EBS 풍 푸른 회색(스틸 블루 상단 바, 연노랑 선택 줄, 빨간 PRD 버튼)으로 덮는다. 라이트·다크 설정과 관계없이 이 색이고(다크 블록과 특이도가 같아 맨 끝에 둬서 이긴다), 해/달 버튼은 숨기며 창 제목 표시줄은 라이트다. QD로 오면 저장된 테마로 돌아간다. 윈도우는 `setTheme(null)`이 창을 다시 그리지 않아, PRD처럼 명시 값을 준 뒤 "시스템 설정"으로 돌아오면 그때의 OS 값을 명시로 넘긴다(그 뒤 OS 테마를 바꾸면 제목 표시줄은 앱을 다시 켤 때까지 그대로)[^theme].
- PRD 역할의 실제 쓰기 권한은 확인하지 않았다(PRD 쓰기 시험 금지).

`writable`을 적지 않은 버킷은 읽기 전용이다. 읽기 전용은 앱 코드에서만 강제한다(버튼 숨김 + Rust 명령 입구에서 거부)[^s3-ops].

# 안전장치

두 버킷 모두 버전 관리가 꺼져 있어 **삭제는 되돌릴 수 없고**, FO/BO DB에 저장된 key·url 참조가 깨질 수 있다. 그래서 이름 바꾸기·삭제는 다음을 지킨다[^s3-ops].

- 이름 바꾸기 = 전부 복사한 뒤에야 원본 삭제. 복사 중 실패하면 만든 복사본만 지우고 원본은 그대로.
- 원본 삭제가 일부만 실패하면 복사본은 두고 남은 원본 key를 알린다(원래 위치를 다시 삭제해 정리).
- 대상 key가 이미 있으면 덮어쓰지 않고 작업 전체를 거부한다. 폴더를 자기 하위로 옮기기도 거부한다.
- 폴더 작업은 한 번에 1,000개(`MAX_FOLDER_OBJECTS`)까지.
- 삭제는 경로 전체를 직접 입력해야 실행된다. 확인 창을 열 때 본 객체 목록을 함께 보내, 그 뒤 폴더 안이 바뀌었으면(다른 사람이 올리거나 지움) 아무것도 지우지 않는다(여러 개 삭제와 같은 장치).
- 엑셀 저장: 체크한 항목(폴더는 안의 파일까지 펼침)을 이름·형식·크기·수정일·Key·공개 URL 칸의 CSV로 저장한다. 한글이 깨지지 않게 UTF-8 BOM을 붙이고, `=`·`+`·`-`·`@`로 시작하는 값은 앞에 `'`를 붙여 엑셀이 수식으로 실행하지 않게 한다. Rust는 `.csv` 경로에만 쓰고, 임시 파일에 다 쓴 뒤 바꿔 넣어 실패해도 기존 파일을 망가뜨리지 않는다[^commands]. 공개 주소가 있는 버킷은 [공개 URL 복사]로 같은 범위의 URL을 한 줄에 하나씩 클립보드에 담는다. 공개 URL은 key를 경로 조각마다 인코딩해(`#`·`?`·공백·한글) 만든다(단일 복사도 같음).
- 여러 개 삭제: 목록의 체크박스로 파일·폴더를 고르면 오른쪽 패널이 선택 요약과 [엑셀(CSV)로 저장]·[선택 해제]·[삭제]로 바뀐다(읽기 전용 버킷은 삭제 버튼만 없다). 확인 창에서 '삭제'를 입력해야 실행된다. 고른 항목을 모두 먼저 검사해(없는 key, 합계 1,000개 초과) 하나라도 걸리면 아무것도 지우지 않는다. 합계를 1,000개로 묶는 건 삭제 요청을 한 번에 보내 중간에 일부만 지워진 채 멈추지 않게 하려는 것이고, 실패하면 확인 창을 닫고 오류 배너를 띄운 뒤 목록을 다시 읽는다(일부가 지워졌을 수 있어 새 목록에서 다시 고른다). 폴더·버킷·검색어를 바꾸거나 새로고침하면 선택을 비운다(같은 화면으로 돌아와도 되살아나지 않는다)[^s3-ops].
- 폴더 만들기: 쓰기 가능 버킷에서만 [새 폴더]가 보이고(검색 중에는 꺼짐), 지금 폴더 아래에 0바이트 폴더 표식(`이름/`)을 만든다. 이름이 비었거나 `/`가 있거나 `.`·`..`이면, 또 같은 이름의 폴더·파일이 이미 있으면 만들지 않는다. 화면과 Rust가 같은 규칙으로 각각 검사한다[^s3-ops]. 새로 만든 폴더와 올린 파일에는 앱을 끌 때까지 `NEW` 표시가 붙는다(저장하지 않음).
- 끌어다 놓아 올리기: 파일을 창에 끌어 오면 화면 전체에 올라갈 위치와 제한을 보여 주고, 놓으면 지금 폴더에 바로 올린다. 한 번에 5개·합계 100MB까지, 폴더는 받지 않는다. 같은 이름의 파일이 이미 있거나 놓은 파일끼리 이름이 같으면 하나도 올리지 않는다(덮어쓰기 없음: 올리기 직전에 한 번 더 확인하고, S3 조건부 쓰기 `If-None-Match: *`로 두 사람이 동시에 올려도 먼저 올라간 파일을 덮어쓰지 않는다[^store]). 모두 검사한 뒤 하나씩 올리고, 하나가 실패해도 나머지는 올린 뒤 실패한 파일과 이유를 남긴다. 확장자로 Content-Type을 붙여 공개 URL에서 이미지가 바로 보이게 하되, html·js는 페이지로 실행되지 않게 일반 파일로 올리고, SVG는 형식은 그대로 두되 `Content-Disposition: attachment`를 붙여 공개 URL을 직접 열면 내려받게 한다(`<img>`로는 그대로 보임)[^s3-ops][^store]. 올리기 확인은 Rust가 창의 드롭 이벤트로 직접 받아 둔 경로(이번 실행에서 끌어다 놓은 파일, 덮어쓰지 않고 쌓음)만 받고, 파일 올리기는 그 확인이 승인한 경로·key 짝만 한 번씩 올린다. 화면 코드가 뚫려도 다른 로컬 파일이나 다른 key로는 올리지 못한다[^commands]. 로그인 전·읽기 전용 버킷·목록 불러오는 중·검색 중·올리는 중에는 막고 이유를 보여 주며, 대화상자가 열려 있으면 무시한다. 웹(`pnpm dev`)에서는 브라우저가 파일을 열어 버리지 않게 드롭만 막는다[^upload].

S3에는 폴더가 없다. 폴더 = `/`로 끝나는 key 접두어이고, 폴더 표식 객체(`/`로 끝나는 0바이트 key)도 함께 옮기고 지운다.

없는 버킷·읽기 전용 버킷 검사는 로그인(자격 증명)보다 먼저 한다. 그래서 로그인하지 않은 상태에서도 그 메시지가 먼저 나온다[^commands].

# 내려받기

"내려받기"는 앱 안 저장 대화상자에서 위치를 고르면 Rust가 S3 객체를 그 위치에 저장한다. 읽기 전용 버킷에서도 된다. 같은 폴더의 임시 파일(`<이름>.<숫자>.part`)에 받은 뒤 성공해야 고른 이름으로 바꾸므로, 실패해도 덮어쓰려던 기존 파일은 남는다. 받는 도중 앱을 강제로 끄면 `.part` 파일이 남을 수 있다[^commands].

상세 패널의 이미지 미리보기를 누르면 화면 가득 크게 본다. ←/→(또는 양옆 버튼)로 지금 목록에 보이는 이미지 사이를 오가고 목록 선택도 같이 바뀌며, Esc나 바깥을 누르면 닫힌다[^viewer].

미리보기 링크(이미지)는 5분짜리 미리 서명된 URL이고, 텍스트는 앞 100KB만 읽는다. 화면에 인라인 스타일이 있어 Tauri가 CSP의 `style-src`를 바꾸지 않게 해 두었다(`dangerousDisableAssetCspModification: ["style-src"]`, 스크립트 보호는 그대로)[^tauri-conf].

# 파일 구조

| 파일 | 책임 |
|---|---|
| `config.json` | SSO 접속 정보·리전·버킷 목록(`src/config.ts`·`src-tauri/src/config.rs`가 읽음) |
| `src-tauri/src/ops.rs` | `Store` 트레이트, 이름 바꾸기·삭제(안전장치 전부) |
| `src-tauri/src/store.rs` | AWS SDK로 `Store` 구현 |
| `src-tauri/src/sso.rs` | SSO 기기 인증, 토큰 파일, 역할 자격 증명 |
| `src-tauri/src/keys.rs` | 액세스 키를 OS 보안 저장소에 저장·읽기·삭제 |
| `src-tauri/src/errors.rs` | 예외 → 화면 메시지(`auth`면 로그인 배너) |
| `src-tauri/src/commands.rs` | 화면이 부르는 Tauri 명령 14개(목록·미리보기·이름 바꾸기·삭제(단일·여러 개 공용)·CSV 저장·새 폴더·올리기 확인·파일 올리기·SSO 로그인 시작·완료·키 로그인·키 계정(끝자리·버킷 목록)·로그아웃·내려받기) |
| `src/lib/view.ts` | 폴더 보기·검색·정렬·표시 형식 |
| `src/app/actions.ts` | Tauri 명령 호출 래퍼(목록·미리보기·이름 바꾸기·삭제·로그인·내려받기). 오류는 던지지 않고 결과 값으로 돌려준다[^actions] |
| `src/app/explorer.tsx` 외 | 화면(`detail-panel.tsx`, `entry-dialogs.tsx`, `settings-dialog.tsx`, `login.tsx`, 끌어다 놓기 `upload.tsx`, 크게 보기 `viewer.tsx`) |

# 명령

```bash
pnpm install
pnpm tauri dev  # 앱 창으로 개발 실행
pnpm test       # node --test, 화면 로직
pnpm test:rust  # cargo test, 가짜 S3·SSO로 로직 검사
pnpm build:app  # 설치 파일 빌드
pnpm lint
```

[^next-config]: next.config.ts
[^package]: package.json
[^config]: config.json
[^commands]: src-tauri/src/commands.rs
[^tauri-conf]: src-tauri/tauri.conf.json
[^s3-ops]: src-tauri/src/ops.rs
[^store]: src-tauri/src/store.rs
[^sso]: src-tauri/src/sso.rs
[^update]: src-tauri/src/update.rs
[^theme]: src/lib/theme.ts
[^keys]: src-tauri/src/keys.rs
[^login]: src/app/login.tsx
[^actions]: src/app/actions.ts
[^upload]: src/app/upload.tsx
[^viewer]: src/app/viewer.tsx
[^spec]: docs/superpowers/specs/2026-12-04-s3-explorer-design.md
