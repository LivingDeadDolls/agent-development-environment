#!/bin/sh
# 新しい worktree（リポジトリの .claude/worktrees/ の中）で claude を起動する。引数があれば、最初の指示として渡す
set -eu
# -- で区切らないと、指示が worktree の名前になる
exec "$(dirname "$0")/open.sh" --worktree ${1+-- "$@"}
