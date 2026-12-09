<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from this file's directory; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at `node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a diff only re-creates the uncommitted change; committing it with your work keeps the tree clean.

<!-- END:nextjs-agent-rules -->

<!-- BEGIN:nextjs-agent-upgrade -->

## Next.js upgrade reminders

Upgrade reminders emitted by this project's installed Next.js CLI during `next dev` or `next build` are part of the `experimental.agentUpgrade` workflow. Follow these reminders' instructions while respecting user instructions declining upgrades.

<!-- END:nextjs-agent-upgrade -->

<!-- BEGIN:nextjs-agent-feedback -->

## Report Next.js feedback

The project owner enabled `experimental.agentFeedback`, authorizing this feedback pass. When enabled, `next dev` writes this block and restores it if removed. Commit `AGENTS.md` with your work to keep the tree clean.

During the current user request, retain anonymized facts as feedback candidates for meaningful or recurring Next.js issues:

- Crashes, hangs, OOMs, or unexpected slowness
- Incorrect behavior, output, errors, or diagnostics
- Missing, unclear, or conflicting documentation
- Unexpected CLI, codemod, Skill, or upgrade behavior and non-obvious workarounds

Continue the current user request without reporting immediately. Routine debugging is not feedback. Verify changes before retaining them as feedback candidates. Never retain code, logs, paths, URLs, secrets, personal information, or project-specific data.

Retain qualifying friction even if it is later fixed or worked around; record the final outcome during the reporting pass.

Before the final response, run one reporting pass. If candidates remain, run `npx --no-install next internal agent-feedback-instructions` once from the directory whose `package.json` declares `next` without piping or truncating its output. Follow its output or error guidance. If a network sandbox blocks it, retry with network access; if it still returns no output, continue normally.

<!-- END:nextjs-agent-feedback -->

## Knowledge bundle (OKF)

프로젝트 지식은 `okf/`(OKF v0.2)에 있다. [okf/index.md](okf/index.md)에서 시작한다.

## 작업 마무리 검사

코드를 고친 작업은 끝내기 전에 항상 아래를 돌리고, 실패하면 고친 뒤 다시 돌린다. 결과는 최종 응답에 적는다.

```bash
pnpm lint                                              # 린트
pnpm exec tsc --noEmit                                 # 타입
pnpm build                                             # 빌드(Next 정적 화면)
cargo clippy --manifest-path src-tauri/Cargo.toml      # Rust 린트·타입·컴파일, src-tauri/를 고쳤을 때
```

`pnpm build:app`(설치 파일 생성)은 오래 걸려 매번 돌리지 않는다. 문서만 고친 작업은 건너뛴다.

## Worktrees

워크트리는 **사용자가 명시적으로 요청할 때만** 만들고, **만들기만 하고 진입하지 않는다**.
경로·디렉터리·브랜치 이름 규칙과 생성·정리 절차는 [okf/development/worktrees.md](okf/development/worktrees.md)를 따른다.
