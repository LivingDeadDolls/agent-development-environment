#!/bin/sh
# タスクと一緒に worktree を消す前に、設定のコマンドか、許可してあるリポジトリの .worktreecleanup を、利用者のシェルで動かす。
# 画面には出ない
[ -n "${TASK_WORKTREE-}" ] || exit 0
command=$PLUGIN_CLEANUP
if [ -z "$command" ]; then
  up=$(git rev-parse --show-cdup)
  # 作ったときのコマンドを自分で決めたプロジェクトでは、リポジトリのファイルは使わない（許可を聞いていない）
  [ -z "$PLUGIN_COMMAND" ] && [ -f "$up.worktreecleanup" ] || exit 0
  "${0%/*}/trust.sh" --check "$up.worktreecleanup" || {
    echo "$up.worktreecleanup is not allowed (new or changed)" >&2
    exit 1
  }
  command="${up:+cd $up && }sh -e .worktreecleanup"
fi
exec "$SHELL" -lic "$command"
