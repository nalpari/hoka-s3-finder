# QD ↔ PRD 환경 전환 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** SSO 로그인 한 번으로 QD(기본)와 PRD 버킷을 오가고, PRD에선 Oracle EBS 풍 테마로 바꾼다.

**Architecture:** `config.json`을 환경 목록(`envs`)으로 바꾼다. Rust는 버킷 이름으로 환경(계정)을 찾아 그 계정의 역할 자격 증명을 계정별로 캐시해 쓴다. 프런트는 현재 환경(저장 안 함, 기본 QD)의 버킷만 보여주고, PRD면 `<html data-env="prd">`로 색 변수를 덮는다.

**Tech Stack:** Tauri 2(Rust, aws-sdk-s3/sso), Next.js 16 정적 화면, React 19, CSS 변수.

**Spec:** `docs/superpowers/specs/2026-12-16-env-switch-design.md`

## Global Constraints

- QD 계정 `874927897637`, PRD 계정 `520183116823`, 역할은 둘 다 `3Top-CustomAccess`, 리전 `ap-northeast-2`.
- QD 버킷: `hoka-qd-contents`(writable, publicBaseUrl `https://hoka-qd-contents.innoplecloud.net`), `hoka-qd-interface-data`.
- PRD 버킷: `hoka-prd-contents`(writable), `hoka-prd-interface-data`, `hoka-stg-contents`(writable). publicBaseUrl 없음.
- 켤 때 늘 QD. 환경 선택은 저장하지 않는다. 액세스 키 로그인엔 전환을 보이지 않는다.
- PRD 쓰기·삭제는 실제로 시험하지 않는다(쓰기 시험은 `hoka-qd-contents/_s3-finder-smoke/` 안에서만).
- 화면 글은 한국어. 커밋은 `<type>: <한글 subject>` + `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. `git add -A` 금지.

## Review Focus

- 환경을 바꾼 뒤 이전 환경의 파일 목록·선택·검색어가 남으면 안 된다 → Task 2에서 `changeBucket`과 같은 초기화를 탄다.
- QD 자격 증명으로 PRD 버킷을 읽으면 403이 난다 → Task 1 `role_cache_is_per_account`가 계정별 호출을 고정한다.
- 로그아웃·다시 로그인하면 두 계정 캐시가 다 비어야 한다 → 기존 `relogin_clears_cached_credentials`가 그대로 통과해야 한다.
- PRD에서 설정의 테마를 바꿔도 PRD 색이 유지되고 제목 표시줄은 라이트여야 한다 → Task 2 `applyTheme`이 `data-env`를 본다, 브라우저 확인.
- 다크 테마 사용자가 PRD로 가면 PRD 색, QD로 돌아오면 다크로 돌아와야 한다 → Task 2 브라우저 확인.

---

### Task 0: 브랜치를 main에 맞추기

- [ ] `git fetch origin && git merge --ff-only origin/main` (feat/tauri는 main에 이미 들어간 커밋뿐, 0.4.0 버전 커밋만 받는다). Expected: Fast-forward, `package.json` version `0.4.0`.

### Task 1: Rust — 환경 설정과 계정별 자격 증명

**Files:**
- Modify: `config.json`, `src-tauri/src/config.rs`, `src-tauri/src/sso.rs`, `src-tauri/src/commands.rs`

**Interfaces:**
- Produces (config.json 모양, Task 2가 씀):
  ```json
  { "sso": { "startUrl": "...", "region": "ap-northeast-2", "roleName": "3Top-CustomAccess" },
    "region": "ap-northeast-2",
    "envs": [ { "name": "QD", "accountId": "874927897637", "buckets": [...] },
              { "name": "PRD", "accountId": "520183116823", "buckets": [...] } ] }
  ```
- Rust: `config::Env { name: String, account_id: String, buckets: Vec<Bucket> }`; `SsoConfig`에서 `account_id` 제거; `Config.envs: Vec<Env>`.
- `pub fn get_bucket(name: &str) -> Result<(&'static Bucket, &'static str /* account_id */), AppError>` — 없으면 기존 문구 "알 수 없는 버킷입니다: {name}".
- `RoleCache.cached: tokio::sync::Mutex<HashMap<String, RoleCredentials>>` (key = account_id). `get` 시그니처 그대로, `clear`는 전부 비움.
- `commands.rs`: `enum Creds { Key(aws_sdk_s3::Client), Sso(&'static str) }`; `find_bucket(...) -> Result<(Bucket, Creds), AppError>`; `client_or_sso(state, c: Creds)`; `s3_client(state, account_id: &str)`.

- [ ] **Step 1: 실패하는 테스트**
  - `config.rs` `loads_repo_config`에 추가: `get_bucket("hoka-prd-contents")` → writable, account `"520183116823"`; `hoka-prd-interface-data` → 읽기 전용; `hoka-stg-contents` → writable, `"520183116823"`; `hoka-qd-contents` → `"874927897637"`.
  - `sso.rs` `role_cache_is_per_account`: 같은 캐시로 계정 `"1"`, `"2"`, `"1"` 순서로 get → `api.count("role") == 2`, calls에 `"role t 1 r"`과 `"role t 2 r"`. (Fake의 role 큐에 자격 증명 2개)
  - `commands.rs`: 로그아웃(SSO) 상태에서 `find_bucket(&s, "hoka-prd-contents")`가 `Creds::Sso("520183116823")`, 기존 키 모드 테스트(`key_mode_uses_key_buckets`)는 `Creds::Key(_)`로 바꾼다.
- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml` → 새 테스트가 컴파일 실패/FAIL.
- [ ] **Step 3: 구현** — 위 Interfaces대로. `config.json`을 Global Constraints 값으로 바꾼다. `s3_client`의 dev 프로필 분기(`S3_FINDER_DEV_PROFILE`)는 그대로 둔다.
- [ ] **Step 4:** `cargo test` 전부 PASS, `cargo clippy --manifest-path src-tauri/Cargo.toml` 경고 0.

### Task 2: 프런트 — 설정 모양과 환경 전환

**Files:**
- Modify: `src/config.ts`, `src/app/explorer.tsx`, `src/lib/theme.ts`, `src/app/globals.css`

**Interfaces:**
- Consumes: Task 1의 config.json 모양.
- `CONFIG` 타입: `sso: { startUrl; region; roleName }`, `region`, `envs: readonly { name: string; accountId: string; buckets: readonly Bucket[] }[]`.
- `explorer.tsx`: `const [envIndex, setEnvIndex] = useState(0)`(저장 안 함); `const env = CONFIG.envs[envIndex]`; SSO 버킷은 `env.buckets`; 데이터 읽는 effect 의존성에 `envIndex` 추가; `who`는 `${env.accountId} · ${CONFIG.sso.roleName} · ${CONFIG.region}`.
- 전환: `.brand`의 `.bucket` 앞에 `.env-switch`(버튼 두 개, `aria-pressed`, 라벨은 `env.name`). `!account`일 때만. 누르면 `setEnvIndex(i)` + `changeBucket(CONFIG.envs[i].buckets[0].name)`.
- `const prd = !account && env.name === 'PRD'`; effect로 `document.documentElement.dataset.env = prd ? 'prd' : ''`(빈 값이면 delete) 후 `applyTheme(savedTheme())`.
- `theme.ts` `applyTheme`: 제목 표시줄 값은 `document.documentElement.dataset.env === 'prd' ? 'light' : (t === 'system' ? null : t)`. `data-theme` 처리는 그대로.
- 해/달 버튼은 `prd`면 렌더하지 않는다.
- CSS(파일 맨 끝, 다크 규칙보다 뒤): `:root[data-env="prd"]`에 `color-scheme: light`와 색 변수 — `--ground #cfdbe9`, `--surface #f7f9fc`, `--raised #e4ebf4`, `--active #d6e0ec`, `--border #a9bad0`, `--rule #dbe3ee`, `--control #8ea3be`, `--text #1c2b3a`, `--muted #4a5d73`, `--accent #3f6596`, `--selected #ffffc0`, `--faint #8a9bb0`. `.bar`는 스틸 블루 `#5a7dab` 바탕·흰 글자(검색칸·select는 흰 바탕 유지). `.env-switch`의 PRD 눌림 상태는 빨강(`#c4242a`) 바탕·흰 글자. 다크 `@media`/`[data-theme=dark]`보다 이기도록 같은 특이도 이상으로 뒤에 둔다.

- [ ] **Step 1:** 구현.
- [ ] **Step 2:** `pnpm lint`, `pnpm exec tsc --noEmit`, `pnpm test`(기존 17개), `pnpm build` 전부 통과.
- [ ] **Step 3: 브라우저 확인**(`pnpm dev`, orca 브라우저): QD 기본·전환 버튼 보임 → PRD 누르면 버킷 select가 PRD 3개, 바/바탕 색 바뀜, 해/달 숨김 → 설정에서 다크 골라도 PRD 색 유지 → QD로 오면 다크 복귀. 콘솔 오류 없음. 스크린샷.
- [ ] **Step 4: 앱 확인**(`pnpm tauri dev`, 사용자 SSO 로그인 상태): QD 목록 → PRD 전환 → `hoka-prd-contents` 목록이 읽힘(읽기만). 쓰기·삭제는 하지 않는다.

### Task 3: 문서와 커밋

- [ ] README·`okf/projects/hoka-s3-finder.md`의 config.json 설명을 `envs` 모양으로, 환경 전환·PRD 테마 한 줄 추가, `okf/log.md` 항목. `.claude/hooks/okf-sync.sh mark </dev/null`.
- [ ] 사용자가 요청하면 커밋: `feat: SSO 로그인 한 번으로 QD·PRD 환경 전환과 PRD 테마 추가` (spec·plan 포함, 파일을 경로로 지정).
