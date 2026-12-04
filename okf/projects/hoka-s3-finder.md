---
type: Project
title: hoka-s3-finder
description: HOKA 프로젝트의 S3 파일을 찾아 확인하는 Next.js 웹 앱. 지금은 create-next-app 초기 상태다.
tags: [s3, nextjs, frontend]
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-04T00:00:00Z }
sources:
  - id: next-config
    resource: ../../next.config.ts
    title: Next.js 설정
  - id: package
    resource: ../../package.json
    title: package.json
---

# 개요

HOKA 프로젝트들이 S3에 올린 파일을 찾아서 확인하는 웹 앱이다.

- Next.js 16.5 (App Router, `src/app`), React 19.3, Tailwind CSS v4, TypeScript[^package]
- React Compiler, `cacheComponents`, `partialPrefetching` 활성. Tailwind는 Turbopack 로더(`@tailwindcss/turbopack`)로 붙인다[^next-config]
- 패키지 매니저: pnpm 12.16.1 (`packageManager`)[^package]

# 현재 상태

create-next-app 초기 화면(`src/app/page.tsx`)만 있다. S3 연동·화면은 아직 없다.
기능을 붙이면 이 문서에 화면과 S3 접근 방식(버킷·자격 증명·권한)을 적는다.

# 명령

```bash
pnpm install
pnpm dev     # http://localhost:3000
pnpm build
pnpm lint
```

[^next-config]: next.config.ts
[^package]: package.json
