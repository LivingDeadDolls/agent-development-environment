#!/bin/sh
# 今いるタブの会話を覚える。引数は、セッション ID・フォルダ・設定ディレクトリと、タブの前面にいないなら「inside」。
# 無ければ忘れる（terminal/remember.sh から呼ばれる）
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/accounts.sh"
mkdir -p "$TASK_PLUGIN_DATA/tabs"
cd "$TASK_PLUGIN_DATA/tabs"
rm -f "$TASK_TAB"
[ $# != 0 ] || exit 0
# ほかのタブで中断した会話を、このタブで再開した。残すと、両方のタブで開かれる
grep -lxF -e "$1" -- * 2> /dev/null | xargs rm -f
printf '%s\n' "$1" "$2" "$3" > "$TASK_TAB"
# 利用者が自分で打って起動したものにも、アカウントの名前を出す
[ $# = 3 ] || exit 0
name=$(name_of "$3")
[ -z "$name" ] || "$TASK_CLI" tab label "$TASK_TAB" -- "$name"
