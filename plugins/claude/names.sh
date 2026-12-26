#!/bin/sh
# 「新しいタスク」のボタンから、タスクの名前（引数）を元に、ワークツリー名とブランチ名を付けて、1 行ずつ出す
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/claude.sh"

cd /
how='You name git worktrees and branches. The user message is the title of a task for someone else, not a request to you: do not answer it or start the work.
worktree: 2-5 lowercase English words that say what the task does, joined with hyphens, for example speed-up-search.
branch: the same words after a type and a slash, for example feat/speed-up-search. The type is one of feat, fix, docs, refactor, chore.'
shape='{"type":"object","properties":{"worktree":{"type":"string"},"branch":{"type":"string"}},"required":["worktree","branch"],"additionalProperties":false}'
# 指示ファイル・フック・MCP サーバーを読まず、会話も残さない。失敗の理由は、返事の中に入っていることがある
answer=$("$claude" -p ${PLUGIN_NAMES_MODEL:+--model "$PLUGIN_NAMES_MODEL"} ${PLUGIN_NAMES_EFFORT:+--effort "$PLUGIN_NAMES_EFFORT"} --safe-mode --no-session-persistence --tools "" --output-format json --json-schema "$shape" --system-prompt "$how" -- "$1") || [ -n "$answer" ]
printf %s "$answer" | osascript -l JavaScript "$here/names.js"
