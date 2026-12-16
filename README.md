# hoka-s3-finder

S3 버킷의 파일을 찾고, 미리 보고, 이름을 바꾸고, 지우는 탐색기입니다. [Next.js](https://nextjs.org)로 만들고 데스크톱 앱으로 배포합니다. 기본 설정은 HOKA QA/개발 버킷(`hoka-qd-contents`, `hoka-qd-interface-data`)입니다.

> **삭제는 되돌릴 수 없습니다.** 버킷 버전 관리가 꺼져 있어 지운 파일은 복구되지 않고, 그 key를 저장해 둔 FO·BO 화면이 깨질 수 있습니다. 이름 바꾸기도 복사 후 원본을 지우는 작업입니다.

## 사용자용: 앱으로 쓰기

1. **전제**: 본인 회사 계정이 AWS IAM Identity Center에 등록되어 있고, 계정 `874927897637`의 `3Top-CustomAccess` 역할이 연결되어 있어야 합니다. 없다면 AWS 관리자에게 요청하세요. SSO 계정을 받을 수 없다면 관리자에게 IAM 액세스 키를 받아 **액세스 키**로 로그인할 수 있습니다(아래 7번).
2. GitHub Releases에서 OS에 맞는 파일을 받아 설치합니다(맥은 애플 실리콘 `HOKA-S3-Finder-mac-arm64.dmg`, 윈도우는 x64 `HOKA-S3-Finder-windows-x64-setup.exe`). 한 번 설치하면 이후 새 버전은 앱을 켤 때 업데이트할지 물어봅니다.
3. 첫 실행 경고 넘기기(서명하지 않은 사내 앱입니다).
   - 맥: "시스템 설정 → 개인정보 보호 및 보안 → 그래도 열기"
   - 윈도우: SmartScreen에서 "추가 정보 → 실행"
4. 로그인 방식에서 **SSO**를 고르고 **브라우저에서 로그인**을 누른 뒤, **브라우저에서 열기**로 열린 페이지에서 확인 코드를 승인합니다. AWS CLI 설치나 `aws configure sso`는 필요 없습니다.
5. 로그인은 보통 8~12시간 유지됩니다. 만료되면 다시 로그인하세요.
6. 상단 바 오른쪽 **톱니바퀴(설정)** 의 **화면** 탭에서 테마(시스템 설정·라이트·다크)를, **계정** 탭에서 로그인·로그아웃을 합니다. 앱 버전은 설정 창 왼쪽 아래에 나옵니다. 톱니바퀴 바로 왼쪽의 **해/달** 버튼을 누르면 라이트와 다크가 바로 바뀝니다.
7. **액세스 키로 로그인하기**: 로그인 방식에서 **액세스 키**를 고르고 관리자에게 받은 Access Key ID와 Secret Access Key를 넣습니다.
   - 앱이 키로 그 계정의 버킷 목록을 읽어, 버킷이 하나라도 보일 때만 로그인하고 키를 저장합니다. 키에 버킷 목록 권한(`s3:ListAllMyBuckets`)이 없으면 로그인되지 않으니 관리자에게 이 권한을 함께 요청하세요. 키는 이 PC의 보안 저장소(윈도우 자격 증명 관리자, 맥 키체인)에만 보관됩니다.
   - 키로 로그인하면 `config.json`의 버킷 대신 그 키로 보이는 버킷이 버킷 목록에 나옵니다(리전은 버킷마다 자동). 업로드·삭제·이름 바꾸기는 앱에서 막지 않고 키의 IAM 권한을 따릅니다.
   - 로그아웃하면 이 PC에서 키가 지워집니다. 키 자체를 막으려면 관리자에게 IAM에서 폐기해 달라고 하세요.
   - 한 번에 한 방식만 씁니다. 액세스 키로 로그인하면 SSO 로그인은 끝나고, 반대도 마찬가지입니다.

## 개발자용

### 요구 사항

- Node.js 24 이상 (`pnpm test`가 TypeScript 테스트 파일을 Node로 바로 실행합니다)
- pnpm 12 (`package.json`의 `packageManager` 필드에 버전이 고정되어 있습니다)
- Rust stable ([rustup](https://rustup.rs)으로 설치)
- 윈도우: Visual Studio C++ Build Tools / 맥: Xcode Command Line Tools (`xcode-select --install`)

### 설치와 실행

운영체제에 맞는 절차를 따르세요. `pnpm tauri dev`를 실행하면 앱 창이 직접 열립니다(브라우저로 접속하지 않습니다).

#### macOS

```bash
# 1. Node.js 설치 (Homebrew 기준)
brew install node

# 2. pnpm 활성화
corepack enable pnpm
# corepack 이 없다면: npm install -g pnpm

# 3. Rust 설치 (Xcode Command Line Tools도 필요: xcode-select --install)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 4. 의존성 설치와 앱 실행
pnpm install
pnpm tauri dev
```

#### Linux

```bash
# 1. Node.js 설치 (nvm 기준, 배포판 패키지 매니저를 써도 됩니다)
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/master/install.sh | bash
source ~/.bashrc
nvm install --lts

# 2. pnpm 활성화
corepack enable pnpm
# corepack 이 없다면: npm install -g pnpm

# 3. Rust 설치 (webkit2gtk, build-essential 등 Tauri Linux 필수 패키지도 필요: https://v2.tauri.app/start/prerequisites/)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 4. 의존성 설치와 앱 실행
pnpm install
pnpm tauri dev
```

#### Windows

PowerShell에서 실행합니다.

```powershell
# 1. Node.js 설치 (winget 기준, https://nodejs.org 설치 파일을 써도 됩니다)
winget install OpenJS.NodeJS.LTS

# 2. pnpm 활성화 (관리자 권한 PowerShell 필요)
corepack enable pnpm
# corepack 이 없다면: npm install -g pnpm

# 3. Rust와 Visual Studio C++ Build Tools 설치
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

# 4. 새 터미널을 열고 의존성 설치와 앱 실행
pnpm install
pnpm tauri dev
```

### 스크립트

| 명령 | 설명 |
| --- | --- |
| `pnpm tauri dev` | 앱 창으로 개발 실행 (화면 개발 서버 `pnpm dev`를 함께 띄움) |
| `pnpm build` | 화면 정적 빌드(`out/`) |
| `pnpm build:app` | 설치 파일 빌드(`tauri build`, 결과는 `src-tauri/target/release/bundle/`). 윈도우에서는 NSIS 설치 파일만, 맥에서는 dmg가 만들어집니다. 자동 업데이트용 서명 파일은 릴리즈 워크플로에서만 만듭니다 |
| `pnpm lint` | ESLint 검사 |
| `pnpm test` | 화면 로직 테스트 |
| `pnpm test:rust` | Rust 로직 테스트 (가짜 S3·SSO로 실행, AWS 접속 없음) |

### 설정과 다른 프로젝트용 빌드

SSO 접속 정보(시작 URL·SSO 리전·역할), 버킷 리전, 환경 목록(`envs`: 환경 이름·계정·버킷)은 루트의 [`config.json`](config.json) 한 파일에만 있습니다(화면과 Rust가 같이 읽습니다). 첫 환경(QD)이 기본이고, 상단 바의 `QD | PRD`로 다시 로그인하지 않고 바꿉니다. PRD에서는 화면이 푸른 회색 PRD 테마로 바뀝니다. 다른 프로젝트용 앱은 이 파일만 바꿔 다시 빌드합니다. 버킷에 `writable: true`를 적지 않으면 읽기 전용입니다.

개발 실행에서 로그인하면 토큰이 `~/.hoka-s3-finder/sso-token.json`에 저장됩니다. 앱과 같은 파일을 씁니다.

시험용 계정으로 확인할 때는 `pnpm tauri dev`를 `S3_FINDER_DEV_PROFILE=<~/.aws 프로필 이름>`으로 띄우면 SSO 대신 그 프로필로 S3에 접속합니다(배포 앱에서는 무시). 버킷과 리전은 `config.json`을 로컬에서만 바꿉니다.

## 참고 자료

- [Next.js 문서](https://nextjs.org/docs)
- [pnpm 문서](https://pnpm.io)
- 프로젝트 지식 문서: [okf/index.md](okf/index.md)
- 설계와 구현 계획: [docs/superpowers/specs/2026-12-04-s3-explorer-design.md](docs/superpowers/specs/2026-12-04-s3-explorer-design.md), [docs/superpowers/plans/2026-12-04-s3-explorer.md](docs/superpowers/plans/2026-12-04-s3-explorer.md)
