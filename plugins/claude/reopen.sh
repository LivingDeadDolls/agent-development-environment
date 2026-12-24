#!/bin/sh
# 中断した会話（Mac の再起動などで、claude ごと止まったもの）を、元のタブで再開する。引数は、タブの番号。無ければ、全部
set -eu
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$TASK_PLUGIN_DATA/tabs"
cd "$TASK_PLUGIN_DATA/tabs"
if [ $# != 0 ]; then
  { IFS= read -r session && IFS= read -r FOLDER; } < "$1"
  INTO=$1
  export FOLDER INTO
  exec "$here/open.sh" --resume "$session"
fi
tabs=$("$TASK_CLI" tab list)
found=
for tab in *; do
  # "" を付けないと、数として比べられて、3.1 と 3.10 が同じになる
  case $(printf '%s\n' "$tabs" | awk -F '\t' -v tab="$tab" '$1 "" == tab "" { print "open:" $3 }') in
    # もう閉じたタブ
    "") rm -f "$tab" ;;
    # 何も動いていない。設定は、そのタブのタスクのもの
    "open:")
      found=1
      TASK_ID=${tab%.*} "$TASK_CLI" claude reopen "$tab"
      ;;
  esac
done
[ -n "$found" ] || {
  case $TASK_LANGUAGE in
    ja) echo "中断した会話はありません" ;;
    *) echo "There are no interrupted conversations" ;;
  esac >&2
  exit 1
}
