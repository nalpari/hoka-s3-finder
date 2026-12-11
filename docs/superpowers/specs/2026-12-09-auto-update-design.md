# 버전 규칙과 자동 업데이트

2026-12-09 사용자와 정한 배포 규칙과 자동 업데이트 구성.

## 브랜치와 배포 흐름

- 작업은 `feat/tauri`에 커밋·푸시한다. `main`에는 직접 푸시하지 않고 `feat/tauri` → `main` PR만 연다(pr_agent 리뷰가 PR에서 돈다).
- 배포: `main` → `release` PR 병합 → `release`에 `v<package.json 버전>` 태그 푸시 → `release.yml`이 빌드·GitHub Release 생성. GitHub 화면에서 Release(새 태그 `v<버전>`, 대상 `release`)를 먼저 만들어도 되고, 그러면 워크플로가 설치 파일·`latest.json`을 그 Release에 올린다.

## 버전

- 첫 배포는 `0.1.0`.
- 정식 배포마다 minor를 올린다: `0.1.0` → `0.2.0` → `0.3.0`.
- 핫픽스만 patch를 올린다: `0.2.0` → `0.2.1`. 핫픽스 진행 방식(어느 브랜치에서 고치는지)은 아직 정하지 않았다.
- 바꿀 곳은 `package.json`과 `src-tauri/Cargo.toml` 두 곳(`tauri.conf.json`은 `../package.json`을 따른다).

## 자동 업데이트

- `tauri-plugin-updater`. 배포 빌드가 켤 때 `https://github.com/nalpari/hoka-s3-finder/releases/latest/download/latest.json`을 확인한다(저장소 공개).
- 새 버전이 있으면 "업데이트 / 나중에"를 묻고, 수락하면 받아서 설치한 뒤 다시 시작한다. 윈도우는 NSIS 설치 프로그램을 `passive` 모드로 띄운다. 확인 실패(오프라인, 릴리즈 없음)는 무시한다. 개발 빌드는 확인하지 않는다.
- 업데이트를 넣은 0.1.0부터 배포한다. 그 전 설치본은 업데이트 기능이 없어 한 번 직접 다시 설치해야 한다.

## 서명 키

- Tauri updater 서명 키(minisign). 공개 키 ID `54BEF816F2827DDE`가 `tauri.conf.json`의 `plugins.updater.pubkey`에 있다.
- 비밀 키·비밀번호는 nalpari가 만들고 보관하며, GitHub Secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`에 넣는다. 잃어버리면 이미 깔린 앱은 더 이상 업데이트를 받지 못한다.
- 업데이트 파일 생성(`createUpdaterArtifacts`)은 릴리즈 워크플로에서 `--config`로만 켠다. 로컬 `pnpm build:app`은 키 없이 그대로 동작한다.

## 릴리즈 산출물(고정 이름)

| 파일 | 용도 |
|---|---|
| `HOKA-S3-Finder-windows-x64-setup.exe` (+ `.sig`) | 윈도우 설치·업데이트 |
| `HOKA-S3-Finder-mac-arm64.dmg` | 맥 첫 설치 |
| `HOKA-S3-Finder-mac-arm64.app.tar.gz` (+ `.sig`) | 맥 업데이트 |
| `latest.json` | 업데이트 확인용(버전, 서명, 파일 주소) |

이름이 고정이라 `releases/latest/download/<이름>`이 항상 최신 파일을 가리킨다.

## 코드 서명

- 윈도우 Authenticode·Apple 공증은 당분간 하지 않는다. 첫 설치 때 SmartScreen/Gatekeeper 경고를 넘겨야 한다.
- 빌드 대상은 윈도우 x64와 애플 실리콘 맥만.
