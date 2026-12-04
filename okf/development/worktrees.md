---
type: Development Procedure
title: Worktrees
description: 명시적으로 요청된 워크트리를 만들고 설정·정리하는 절차. 만든 뒤 진입하지 않는다.
tags: [development, git, worktrees]
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-04T00:00:00Z }
---

# Worktrees

**사용자가 명시적으로 요청할 때만 만든다.** 브랜치를 새로 파거나 기능 작업을 해달라는 요청은
평소대로 git으로 처리한다.

| 플랫폼        | 위치                                                |
| ------------- | --------------------------------------------------- |
| Windows       | `C:\workspace\.worktrees\hoka-s3-finder\<관광명소>` |
| macOS / Linux | `~/.worktrees/hoka-s3-finder/<관광명소>`            |

- **워크트리 디렉터리 이름은 세계 관광명소**, 소문자 kebab-case: `machu-picchu`, `santorini`, `angkor-wat`
- **브랜치 이름은 포켓몬**, 소문자. 직접 고르지 않고 `scripts/pick-branch-name.sh`로 뽑는다.

# 전제

이 저장소는 `hoka-s3-finder` 하나만 담은 단일 프로젝트 저장소다(`main` 브랜치).
`origin`은 GitHub이고, 절차는 `origin/main`을 기준으로 삼는다.

# 생성

**만들기만 하고 진입하지 않는다.** `EnterWorktree`를 호출하지 않는다. `name`으로 부르면 위치가
저장소 안 `.claude/worktrees/`로 고정되어 위 경로 규칙을 지킬 수 없고, `path`로 부르면 세션이
그 워크트리로 옮겨 가 요청하지 않은 작업 디렉터리 변경이 된다. 진입은 사용자가 직접 정한다.

아래는 macOS / Linux용 예시이고, 저장소 루트(`hoka-s3-finder/`)에서 실행한다.

```bash
git fetch -q origin
BR=$(scripts/pick-branch-name.sh) || exit 1    # 로컬·원격에 없는 포켓몬을 무작위로 뽑는다

WT=~/.worktrees/hoka-s3-finder/<관광명소>
git worktree add "$WT" -b "$BR" origin/main

# 버전관리 안 되는 설정 파일을 옮긴다. 없는 파일은 건너뛴다.
for f in .env.local .claude/settings.local.json; do
  [ -f "$f" ] || continue
  mkdir -p "$WT/$(dirname "$f")"
  cp -p "$f" "$WT/$f"
done

# node_modules 는 워크트리로 딸려오지 않는다.
(cd "$WT" && pnpm install --frozen-lockfile)
```

여기서 끝낸다. 만든 경로와 브랜치 이름을 알려주고, 이어지는 작업은 사용자의 다음 지시를 기다린다.

# 복사 대상

**추적하지 않는 설정 파일을 추가하면 같은 변경에서 위 목록에도 넣는다.**

| 대상                          | 처리                                         | 이유                                                                       |
| ----------------------------- | -------------------------------------------- | -------------------------------------------------------------------------- |
| `.env.local`                  | 복사                                         | `.gitignore`가 `.env*`를 무시한다. S3 접근 설정을 두면 여기에 둔다.         |
| `.claude/settings.local.json` | 복사                                         | 개인 Claude Code 설정이라 git에 없다.                                      |
| `node_modules`                | `pnpm install --frozen-lockfile`로 새로 설치 | 추적하지 않는 디렉터리라 딸려오지 않는다.                                  |
| `.next/`, `next-env.d.ts`     | 복사하지 않음                                | 생성물이다. `pnpm dev`/`pnpm build`가 다시 만든다.                         |

# 포트

메인 체크아웃과 워크트리에서 같은 앱을 동시에 띄우면 기본 포트(3000)가 충돌한다.
워크트리 쪽을 바꿔 띄운다: `pnpm dev -p 3001`

# 브랜치 이름

**브랜치 이름은 `scripts/pick-branch-name.sh`로 뽑는다.** 스크립트 안의 포켓몬 목록에서 로컬·원격
브랜치에 이미 있는 이름을 빼고 무작위로 하나 고른다. 원격 조회에 실패하면 종료 코드 1로 멈춘다.

**푸시 전에도 다시 대조한다.** upstream이 없는 브랜치(첫 푸시)는 푸시 전에 확인하고, 이미 있으면
푸시하지 말고 다른 포켓몬으로 바꾼다.

```bash
git ls-remote --heads origin <현재 브랜치>    # 종료 코드 0에 출력이 비어야 푸시 가능
git branch -m "$(scripts/pick-branch-name.sh)"    # 출력이 있으면 새 이름으로 바꾼다
```

# 정리

작업이 끝나면 `git worktree remove <경로>`로 정리한다.
