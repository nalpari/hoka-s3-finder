#!/bin/bash
# 코드가 okf/ 문서를 마지막으로 맞춘 상태에서 달라졌는지 git 해시로 판단한다.
# okf/.synced 에 감시 대상 파일마다 "<blob 해시> <경로>" 를 한 줄씩 둔다.
#   status: 기준과 내용이 다른 파일(추가·삭제 포함)을 출력한다.
#   mark:   지금 상태를 기준으로 okf/.synced 를 다시 쓴다.
#   check:  Stop 훅. 다른 파일이 있으면 종료를 한 번 막고 okf 갱신을 요청한다.
# 커밋 여부와 무관하게 내용만 비교하므로 Bash·사람·다른 에이전트가 고친 것도 잡힌다.
# 윈도우(Git Bash)에서도 돌도록 jq는 쓰지 않는다. 줄 끝은 .gitattributes가 LF로 고정한다.
set -euo pipefail
root="${CLAUDE_PROJECT_DIR:-$(git rev-parse --show-toplevel)}"
cd "$root"
synced=okf/.synced
watch=(src src-tauri config.json next.config.ts package.json tsconfig.json)

snapshot() {
  local files
  files=$(git -c core.quotepath=off ls-files -co --exclude-standard -- "${watch[@]}" |
    while IFS= read -r f; do [ -f "$f" ] && echo "$f"; done | LC_ALL=C sort -u)
  [ -n "$files" ] || return 0
  paste -d' ' <(git hash-object --stdin-paths <<<"$files") <(echo "$files")
}

changed() {
  diff <(cat "$synced" 2>/dev/null) <(snapshot) | sed -n 's/^[<>] [0-9a-f]* //p' | LC_ALL=C sort -u || true
}

case "${1:-}" in
  status) changed ;;
  mark) snapshot >"$synced" ;;
  check)
    # 이미 한 번 막아서 다시 온 종료면 통과시킨다. 안 그러면 무한히 막힌다.
    grep -Eq '"stop_hook_active"[[:space:]]*:[[:space:]]*true' && exit 0
    files=$(changed)
    [ -n "$files" ] || exit 0
    # exit 2 + stderr = 종료를 막고 이 메시지를 Claude에게 준다.
    echo "okf/ 문서를 마지막으로 맞춘 뒤 코드가 바뀌었습니다: $(paste -sd ',' - <<<"$files" | sed 's/,/, /g'). okf/ 문서(OKF v0.2)의 내용과 어긋나는지 확인하세요. 어긋나면 해당 concept 문서를 고치고 generated.at을 갱신하며, okf/log.md에 오늘 날짜로 항목을 추가하세요. 새 concept을 만들면 okf/index.md에도 올리세요. 문서에 영향이 없으면 문서는 고치지 마세요. 어느 쪽이든 확인을 마쳤으면 .claude/hooks/okf-sync.sh mark 를 실행해 기준을 갱신하세요." >&2
    exit 2
    ;;
  *) echo "usage: $0 status|mark|check" >&2; exit 2 ;;
esac
