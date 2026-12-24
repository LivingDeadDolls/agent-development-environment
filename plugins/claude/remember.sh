#!/bin/sh
# 今いるタブの会話を覚える。引数は、セッション ID・フォルダ・設定ディレクトリ。無ければ忘れる（terminal/remember.sh から呼ばれる）
set -eu
mkdir -p "$TASK_PLUGIN_DATA/tabs"
cd "$TASK_PLUGIN_DATA/tabs"
rm -f "$TASK_TAB"
[ $# != 0 ] || exit 0
# ほかのタブで中断した会話を、このタブで再開した。残すと、両方のタブで開かれる
grep -lxF -e "$1" -- * 2> /dev/null | xargs rm -f
printf '%s\n' "$@" > "$TASK_TAB"
