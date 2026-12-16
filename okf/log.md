# Directory Update Log

## 2026-12-16

- **hoka-s3-finder (QD↔PRD 전환 다듬기)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 환경 전환에 로그아웃 뒤 QD 복귀, 올리는 중 잠김, 키 확인 뒤 표시, 오류 줄 지움을 적었다.
- **hoka-s3-finder (QD↔PRD 리뷰 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) PRD 버킷 공개 URL을 "없음"으로 고쳤다(복사 버튼이 없다). PRD 테마에 제목 표시줄 복귀 처리를 적었다.
- **hoka-s3-finder (QD↔PRD 환경 전환)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 버킷 절을 환경(QD·PRD) 표로 바꾸고, 환경 전환(버킷 이름으로 계정 찾기·계정별 자격 증명 캐시)과 PRD 테마를 적었다.

## 2026-12-14

- **hoka-s3-finder (PR #8 리뷰 반영, DEV-33)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 수동 업데이트 항목에 받는 중 로그아웃도 막는 점을 적었다.
- **hoka-s3-finder (수동 업데이트 확인, DEV-33)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 설정 창에 정보 탭(버전·업데이트 확인)을 적고 수동 확인·설치 흐름과 막는 상황을 적었다.
- **hoka-s3-finder (Codex 리뷰 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)에 단일 삭제도 확인한 목록에 고정하는 점, 늦은 SSO 승인이 키를 지우지 않는 점, CSV를 임시 파일로 쓰는 점을 적고 명령 수를 14개로 고쳤다.
- **hoka-s3-finder (올리기 승인 방식 반영, DEV-29)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 올리기 항목을 머지된 방식에 맞췄다. 드롭 경로는 쌓아 두고, 파일 올리기는 올리기 확인이 승인한 경로·key 짝만 한 번씩 허용한다.
- **hoka-s3-finder (PR #7 리뷰 반영, DEV-29)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 올리기 항목에 조건부 쓰기(`If-None-Match: *`), SVG 내려받기 처리, 드롭한 경로만 읽는 점을 적었다.
- **hoka-s3-finder (이미지 크게 보기, DEV-30)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 내려받기 절에 미리보기를 눌러 크게 보고 ←/→로 넘기는 동작을 적고, 현재 상태·명령 수(15개)·파일 구조를 고쳤다.
- **hoka-s3-finder (끌어다 놓아 올리기, DEV-29)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 안전장치에 올리기 제한(5개·100MB·폴더 거절), 덮어쓰기 없음, 일부 실패 처리, Content-Type, 막는 상황을 적었다.
- **hoka-s3-finder (폴더 만들기, DEV-28)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 안전장치에 새 폴더의 이름 규칙과 NEW 표시를 적었다.
- **hoka-s3-finder (PR #6 리뷰 반영, DEV-31·DEV-32)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)에 화면이 바뀌면 선택을 비우는 점, 삭제 실패 시 확인 창을 닫고 다시 고르게 하는 점, 공개 URL 인코딩을 적었다.
- **hoka-s3-finder (웹으로 열 때 안내)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 실행 전제에 개발 주소를 브라우저로 열면 "데스크톱 앱에서만 쓸 수 있습니다"만 띄우고 Tauri 호출을 `isTauri()`로 막는다는 점을 적었다.
- **hoka-s3-finder (여러 개 삭제 리뷰 반영, DEV-31)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 여러 개 삭제 항목에 합계 1,000개 제한과 그 이유, 실패 시 목록 다시 읽기를 적었다.

## 2026-12-11

- **hoka-s3-finder (선택 항목 엑셀 저장 반영, DEV-32)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)에 체크한 항목을 CSV(엑셀)로 저장하는 기능과 공개 URL 여러 개 복사, 읽기 전용 버킷의 체크박스, 명령 12개를 적었다.
- **hoka-s3-finder (여러 개 삭제 반영, DEV-31)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 안전장치에 체크박스 선택과 여러 개 삭제('삭제' 입력, 전부 검사 후 일괄 삭제, 선택 풀림 조건)를 적고, 명령 수를 11개로 고쳤다.
- **hoka-s3-finder (설치 훅 리뷰 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 설치 훅 설명에 남은 `.old` 파일은 다음 업데이트 때 지우는 점과 설치 실패 시 되돌리기를 적었다.
- **hoka-s3-finder (McAfee 업데이트 막힘 우회 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 자동 업데이트 항목에 McAfee가 `app.exe`를 쥐어 설치 전 검사가 멈추는 문제와, 업데이트 모드에서만 기존 exe를 옮기는 설치 훅을 적었다.
- **hoka-s3-finder (PR #4 리뷰 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 키 로그인 항목에 "IAM 권한에 따름" 표시, 늦게 온 버킷 목록 버리기, 목록 실패 시 예전 파일 비우기를 적었다.
- **hoka-s3-finder (키 로그인 버킷 목록 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)에 키 로그인이 `ListBuckets`로 키의 버킷을 읽어 `config.json` 대신 쓰고(목록 권한이 없거나 비면 로그인 불가), 버킷별 리전, 쓰기는 IAM에 맡기는 점을 적었다.
- **hoka-s3-finder (해/달 테마 버튼 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 설정 창 항목에 상단 바 해/달 버튼(라이트↔다크 전환, 누르면 시스템 설정에서 벗어남)을 적었다.
- **hoka-s3-finder (설정 탭·액세스 키 로그인 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)에 설정 창 왼쪽 탭(화면·계정)과 계정 탭 로그인, SSO/액세스 키 선택 로그인 폼, 키 확인(버킷 목록 한 번 읽기)과 OS 보안 저장소 보관, 한 번에 한 방식, 상단 바 키 끝 4자리 표시, 폐기된 키면 로그인 배너가 뜨는 점을 적고 파일 표에 `keys.rs`·`login.tsx`를 더했다.

## 2026-12-10

- **hoka-s3-finder (설정 창 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 실행 전제에 톱니바퀴 설정 창(테마 시스템·라이트·다크, 로그아웃, 버전), 테마 저장 위치와 첫 그리기 전 적용, Orca 기준 다크 색과 두 번 적힌 다크 블록, 로그아웃 동작(토큰 폐기 시도 후 로컬 삭제, 브라우저 포털 로그인은 남음, 기기 관리는 관리자 콘솔만)을 적었다.

## 2026-12-09

- **hoka-s3-finder (자동 업데이트 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md) 실행 전제에 배포 빌드가 켤 때 GitHub Releases `latest.json`으로 새 버전을 확인하고 물어본 뒤 설치·재시작한다는 점, 수락 뒤 실패는 창으로 알린다는 점과 서명 검증을 적었다. 버전·배포 규칙은 OKF가 아니라 `docs/superpowers/specs/2026-12-09-auto-update-design.md`에 둔다.

- **hoka-s3-finder (Tauri 전환 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)와 [index](/index.md)의 Electron·127.0.0.1 서버 설명을 Tauri 구조(정적 화면 + Rust 명령)로 바꾸고, 파일 구조를 `src-tauri/src`(ops·store·sso·errors·commands)로, 명령을 `pnpm tauri dev`·`pnpm test:rust`·`pnpm build:app`으로 고쳤다.
- **hoka-s3-finder (후속 수정 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)의 설정 위치를 `config.json`으로, 현재 상태를 SSO 값 반영 완료·실제 S3 확인과 맥 빌드 남음으로 고치고, 내려받기(저장 대화상자, `.part` 임시 파일 뒤 교체), 버킷 검사가 로그인보다 먼저인 점, 로그인 링크 허용 주소, 개발 전용 `S3_FINDER_DEV_PROFILE`, CSP `style-src` 설정을 적었다.
- **OKF 동기화 훅 (git 해시 기준으로 변경)**(사용자 요청 2026-12-09): `.claude/hooks/okf-sync.sh`가 Edit 기록 대신 `okf/.synced`(감시 대상 파일별 blob 해시)와 현재 내용을 비교한다. Bash·사람이 고친 변경도 잡고, `hoka-cnp`가 커밋 전에 `status`로 확인한다.

## 2026-12-07

- **hoka-s3-finder (탐색기 구현 반영)**: [hoka-s3-finder](/projects/hoka-s3-finder.md)의 현재 상태를 create-next-app 초기에서 탐색기 구현으로 바꾸고, 앱 안 SSO 로그인·토큰 파일 위치, 버킷 표, 이름 바꾸기·삭제 안전장치, 파일 구조, `pnpm test`를 적었다. SSO 시작 URL·리전과 Electron 배포는 아직 남았다.

## 2026-12-04

- **OKF bundle (지식 번들 추가)**(사용자 요청 2026-12-04): hoka-dev-bo의 `okf/`(OKF v0.2) 구조를 따라 번들을 만들었다. [hoka-s3-finder](/projects/hoka-s3-finder.md), [Worktrees](/development/worktrees.md)를 두고, 코드가 바뀌면 문서 갱신을 확인하는 `.claude/hooks/okf-sync.sh` 훅을 붙였다. hoka-dev-bo의 화면·엑셀·코딩 컨벤션 문서는 백오피스 전용이라 옮기지 않았다.
