#!/bin/sh
# タブの会話を分岐して、新しいタブで開く。元の会話も、そのまま続けられる。引数は、タブの番号（無ければ、今いるタブ）と、最初の指示
set -eu
here=$(dirname "$0")
tab=${1-${TASK_TAB-}}
[ $# = 0 ] || shift
# CLI が読めない TASK_ID や、数字に直すと書き方が変わる番号を渡すと、次も違うタスクとみなして呼び続ける
valid_tab() {
  case $tab in
    *[!0-9.]* | 0* | *.0*) return 1 ;;
    *.*) [ "${tab%.*}" -gt 0 ] && [ "${tab##*.}" -gt 0 ] ;;
    *) return 1 ;;
  esac
}
valid_tab 2> /dev/null || {
  case $TASK_LANGUAGE in
    ja) echo "タブの番号を 3.7 のように指定してください" ;;
    *) echo "Provide a tab number such as 3.7" ;;
  esac >&2
  exit 1
}
# 設定も開く所も、そのタブのタスクのものにする
[ "${TASK_ID-}" = "${tab%.*}" ] || exec env TASK_ID="${tab%.*}" "$TASK_CLI" codex fork "$tab" "$@"
. "$here/accounts.sh"
[ -z "$chosen" ] || {
  case $TASK_LANGUAGE in
    ja) echo "分岐した会話は、元の会話と同じアカウントで開きます。--account は付けられません" ;;
    *) echo "A forked conversation opens with the account of the original, so --account can't be used" ;;
  esac >&2
  exit 1
}
if recall_live "$tab"; then
  export FOLDER
  exec "$here/open.sh" fork "$session" ${1+-- "$@"}
fi
# 覚えていなくても、アカウントが 1 つなら、codex の一覧から選んでもらえる
if [ $# = 0 ] && [ "$(accounts | wc -l)" -eq 1 ]; then exec "$here/open.sh" fork; fi
case $TASK_LANGUAGE in
  ja) echo "このタブの会話が分かりません。設定の「会話をタブごとに覚える」をオンにした後で開き、1 回でもやり取りした Codex で使えます" ;;
  *) echo "Can't tell which conversation is in this tab. Turn on “Remember conversations per tab” in the settings, then use this with Codex tabs opened after that, once you have sent a message" ;;
esac >&2
exit 1
