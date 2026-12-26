#!/bin/sh
# 中断した会話（Mac の再起動などで、codex ごと止まったもの）を、元のタブで再開する。引数は、タブの番号。無ければ、全部
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/accounts.sh"
mkdir -p "$TASK_PLUGIN_DATA/tabs"
cd "$TASK_PLUGIN_DATA/tabs"
tabs=$("$TASK_CLI" tab list)
# "" を付けないと、数として比べられて、3.1 と 3.10 が同じになる
state() { printf '%s\n' "$tabs" | TAB=$1 awk -F '\t' 'NF >= 3 && $1 "" == ENVIRON["TAB"] "" { print "open:" $3 }'; }
if [ $# != 0 ]; then
  # まとめて再開するときも、一覧を取った後に別のコマンドが動き始めていないか、ここでもう一度確かめる
  [ "$(state "$1")" = "open:" ] || {
    case $TASK_LANGUAGE in
      ja) echo "タブが閉じているか、コマンドが動いているため、会話を再開できません" ;;
      *) echo "Can't resume the conversation because the tab is closed or a command is running" ;;
    esac >&2
    exit 1
  }
  # 番号を指定して呼んだときも、再開するタブのプロジェクトの設定を使う
  [ "${TASK_ID-}" = "${1%.*}" ] || exec env TASK_ID="${1%.*}" "$TASK_CLI" codex reopen "$1"
  recall "$1"
  INTO=$1
  export FOLDER INTO
  exec "$here/open.sh" resume "$session"
fi
found=
for tab in *; do
  case $(state "$tab") in
    # もう閉じたタブ
    "") rm -f "$tab" ;;
    # 何も動いていない。設定は、そのタブのタスクのもの
    "open:")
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
