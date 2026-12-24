#!/bin/sh
# タブの会話を分岐して、新しいタブで開く。元の会話も、そのまま続けられる。引数は、タブの番号（無ければ、今いるタブ）と、最初の指示
set -eu
tab=${1-${TASK_TAB-}}
[ $# = 0 ] || shift
# 設定も開く所も、そのタブのタスクのものにする
[ "${TASK_ID-}" = "${tab%.*}" ] || exec env TASK_ID="${tab%.*}" "$TASK_CLI" claude fork "$tab" "$@"
{ IFS= read -r session && IFS= read -r FOLDER; } 2> /dev/null < "$TASK_PLUGIN_DATA/tabs/$tab" || {
  case $TASK_LANGUAGE in
    ja) echo "このタブの会話が分かりません。プラグインを有効にした後で開いたタブの claude で使えます" ;;
    *) echo "Can't tell which conversation is in this tab. This works with claude in tabs opened after the plugin was enabled" ;;
  esac >&2
  exit 1
}
export FOLDER
exec "$(dirname "$0")/open.sh" --resume "$session" --fork-session ${1+-- "$@"}
