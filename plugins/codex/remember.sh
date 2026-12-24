#!/bin/sh
# 今いるタブの会話を覚える。引数は、設定ディレクトリ・codex のプロセスの番号・hook に届いたもの（open.sh が渡す hook から呼ばれる）。
# 利用者が自分で終えたときは忘れる。端末ごと止まったときは忘れないので、後で再開できる
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/accounts.sh"
field() { printf %s "$2" | plutil -extract "$1" raw -o - -; }
session=$(field session_id "$3")
mkdir -p "$TASK_PLUGIN_DATA/tabs"
cd "$TASK_PLUGIN_DATA/tabs"
if [ "$(field hook_event_name "$3")" = SessionEnd ]; then
  # 新しい会話に移った後に、前の会話の終わりが届くことがある
  [ "$(head -n 1 "$TASK_TAB" 2> /dev/null)" != "$session" ] || rm "$TASK_TAB"
  exit
fi
# ほかのタブで中断した会話を、このタブで再開した。残すと、両方のタブで開かれる
grep -lxF -e "$session" -- * 2> /dev/null | xargs rm -f
printf '%s\n' "$session" "$(field cwd "$3")" "$1" "$2" > "$TASK_TAB"
"$TASK_CLI" tab label "$TASK_TAB" "$(name_of "$1")"
