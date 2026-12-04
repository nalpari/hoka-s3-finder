# hoka-s3-finder

[Next.js](https://nextjs.org)로 만든 S3 탐색기 프로젝트입니다. 패키지 매니저는 [pnpm](https://pnpm.io)을 씁니다.

## 요구 사항

- Node.js 20.9.0 이상
- pnpm 12 (`package.json`의 `packageManager` 필드에 버전이 고정되어 있습니다)

## 설치와 실행

운영체제에 맞는 절차를 따르세요. 개발 서버가 뜨면 브라우저에서 [http://localhost:3000](http://localhost:3000)을 엽니다.

### macOS

```bash
# 1. Node.js 설치 (Homebrew 기준)
brew install node

# 2. pnpm 활성화
corepack enable pnpm
# corepack 이 없다면: npm install -g pnpm

# 3. 의존성 설치와 개발 서버 실행
pnpm install
pnpm dev
```

### Linux

```bash
# 1. Node.js 설치 (nvm 기준, 배포판 패키지 매니저를 써도 됩니다)
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/master/install.sh | bash
source ~/.bashrc
nvm install --lts

# 2. pnpm 활성화
corepack enable pnpm
# corepack 이 없다면: npm install -g pnpm

# 3. 의존성 설치와 개발 서버 실행
pnpm install
pnpm dev
```

### Windows

PowerShell에서 실행합니다.

```powershell
# 1. Node.js 설치 (winget 기준, https://nodejs.org 설치 파일을 써도 됩니다)
winget install OpenJS.NodeJS.LTS

# 2. pnpm 활성화 (관리자 권한 PowerShell 필요)
corepack enable pnpm
# corepack 이 없다면: npm install -g pnpm

# 3. 새 터미널을 열고 의존성 설치와 개발 서버 실행
pnpm install
pnpm dev
```

## 스크립트

| 명령 | 설명 |
| --- | --- |
| `pnpm dev` | 개발 서버 실행 |
| `pnpm build` | 프로덕션 빌드 |
| `pnpm start` | 빌드 결과로 서버 실행 (`pnpm build` 먼저 실행) |
| `pnpm lint` | ESLint 검사 |

`src/app/page.tsx`를 고치면 페이지가 자동으로 갱신됩니다.

## 참고 자료

- [Next.js 문서](https://nextjs.org/docs)
- [pnpm 문서](https://pnpm.io)
- 프로젝트 지식 문서: [okf/index.md](okf/index.md)
