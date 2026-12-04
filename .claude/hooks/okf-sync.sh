#!/bin/bash
# 코드를 고치면 okf/ 문서도 맞춰야 하는지 Claude가 응답을 끝내기 전에 한 번 확인하게 한다.
#   track: PostToolUse(Edit|Write)에서 바뀐 코드 파일을 기록한다.
#   check: Stop에서 기록이 있으면 종료를 한 번 막고 okf 갱신을 요청한다.
# ponytail: Bash(sed 등)로 고친 파일은 잡지 않는다. 필요해지면 Stop에서 git status 비교로 바꾼다.
set -euo pipefail
root="${CLAUDE_PROJECT_DIR:-$(pwd)}"
pending="$root/.claude/.okf-pending"
input=$(cat)

case "${1:-}" in
  track)
    file=$(jq -r '.tool_input.file_path // empty' <<<"$input")
    rel="${file#"$root"/}"
    case "$rel" in
      src/*|next.config.ts|package.json|tsconfig.json)
        grep -qxF "$rel" "$pending" 2>/dev/null || echo "$rel" >>"$pending" ;;
    esac
    ;;
  check)
    # 이미 한 번 막아서 다시 온 종료면 통과시킨다. 안 그러면 무한히 막힌다.
    [ "$(jq -r '.stop_hook_active' <<<"$input")" = "true" ] && exit 0
    [ -s "$pending" ] || exit 0
    files=$(paste -sd ',' "$pending" | sed 's/,/, /g')
    rm -f "$pending"
    jq -n --arg files "$files" '{
      decision: "block",
      reason: ("이번 작업에서 코드가 바뀌었습니다: " + $files + ". okf/ 문서(OKF v0.2)의 내용과 어긋나는지 확인하세요. 어긋나면 해당 concept 문서를 고치고 generated.at을 갱신하며, okf/log.md에 오늘 날짜로 항목을 추가하세요. 새 concept을 만들면 okf/index.md에도 올리세요. 문서에 영향이 없으면 수정하지 말고 그대로 마치세요.")
    }'
    ;;
esac
