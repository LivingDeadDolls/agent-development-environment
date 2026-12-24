#!/bin/sh
# アカウントを選んで claude を起動する。引数が無ければ、新しいタブに一覧を出す（ask.sh）。選ばれたら、そのフォルダを引数にして、
# 一覧のタブからもう一度呼ばれ、そのタブで起動する
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# = 0 ]; then
  tab=$("$TASK_CLI" tab open)
  [ -n "${TASK_TAB-}" ] || "$TASK_CLI" tab focus "$tab"
  "$TASK_CLI" tab send "$tab" "$("$TASK_CLI" quote "$here/ask.sh" "$PLUGIN_CONFIG_DIR" "$PLUGIN_ACCOUNTS")" --enter
  echo "$tab"
  exit
fi
# 一覧が終わって、シェルに戻るのを待つ
for _ in $(seq 50); do
  [ -n "$("$TASK_CLI" tab list | awk -F '\t' -v tab="$TASK_TAB" '$1 "" == tab "" { print $3 }')" ] || break
  sleep 0.1
done
INTO=$TASK_TAB
PLUGIN_CONFIG_DIR=$1
export INTO
exec "$here/open.sh"
