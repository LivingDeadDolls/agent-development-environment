#!/bin/sh
# 中断した会話（Mac の再起動などで、codex ごと止まったもの）を、元のタブで再開する。引数は、タブの番号。無ければ、全部
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/accounts.sh"
mkdir -p "$TASK_PLUGIN_DATA/tabs"
cd "$TASK_PLUGIN_DATA/tabs"
if [ $# != 0 ]; then
  recall "$1"
  INTO=$1
  export FOLDER INTO
  exec "$here/open.sh" resume "$session"
fi
# 一覧の途中で失敗したら、まだ出ていないタブを閉じたとみなさずに止める
tabs=$("$TASK_CLI" tab list)
actions=$(printf '%s\n' "$tabs" | awk -F '\t' '
  # 引数は保存したファイルの名前。中身は読まず、一覧だけを標準入力から読む
  BEGIN { n = ARGC; ARGC = 1 }
  {
    # ./ を付けて文字列で引く（3.1 と 3.10 は別）。同じ番号が複数行あれば再開しない
    file = "./" $1
    idle[file] = !(file in idle) && $3 == ""
  }
  END {
    for (i = 1; i < n; i++) {
      file = ARGV[i]
      tab = substr(file, 3)
      if (tab !~ /^[0-9]+\.[0-9]+$/) continue
      if (!(file in idle)) print "closed:" tab
      else if (idle[file]) print "idle:" tab
    }
  }' ./*)
found=
for action in $actions; do
  tab=${action#*:}
  case $action in
    # もう閉じたタブ
    closed:*) rm -f "$tab" ;;
    # 何も動いていない。設定は、そのタブのタスクのもの
    idle:*)
      found=1
      TASK_ID=${tab%.*} "$TASK_CLI" codex reopen "$tab"
      ;;
  esac
done
[ -n "$found" ] || {
  case $TASK_LANGUAGE in
    ja) echo "中断した会話はありません。設定の「会話をタブごとに覚える」をオンにした後の会話が対象です" ;;
    *) echo "There are no interrupted conversations. Only those started after turning on “Remember conversations per tab” in the settings are counted" ;;
  esac >&2
  exit 1
}
