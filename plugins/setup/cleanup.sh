#!/bin/sh
# タスクと一緒に worktree を消す前に、設定のコマンドを、利用者のシェルで動かす。画面には出ない
[ -n "${TASK_WORKTREE-}" ] && [ -n "$PLUGIN_CLEANUP" ] || exit 0
exec "$SHELL" -lic "$PLUGIN_CLEANUP"
