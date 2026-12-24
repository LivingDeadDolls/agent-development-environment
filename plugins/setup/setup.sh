#!/bin/sh
# worktree を作ったタスクで、設定のコマンドを、新しいタブで動かす。使っているタブは、前に出たまま
set -eu
[ -n "${TASK_WORKTREE-}" ] && [ -n "$PLUGIN_COMMAND" ] || exit 0
tab=$("$TASK_CLI" tab open)
"$TASK_CLI" tab send "$tab" --enter -- "$PLUGIN_COMMAND"
