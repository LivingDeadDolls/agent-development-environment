#!/bin/sh
# タブの会話を分岐して、新しいタブで開く。元の会話も、そのまま続けられる。引数は、タブの番号（無ければ、今いるタブ）と、最初の指示
set -eu
here=$(dirname "$0")
tab=${1-${TASK_TAB-}}
[ $# = 0 ] || shift
# 設定も開く所も、そのタブのタスクのものにする
[ "${TASK_ID-}" = "${tab%.*}" ] || exec env TASK_ID="${tab%.*}" "$TASK_CLI" claude fork "$tab" "$@"
. "$here/accounts.sh"
[ -z "$chosen" ] || fail "分岐した会話は、元の会話と同じアカウントで開きます。--account は付けられません" \
  "A forked conversation opens with the account of the original, so --account can't be used"
recall "$tab" || fail "このタブの会話が分かりません。プラグインを有効にした後で開いたタブの claude で使えます" \
  "Can't tell which conversation is in this tab. This works with claude in tabs opened after the plugin was enabled"
export FOLDER
exec "$here/open.sh" --resume "$session" --fork-session ${1+-- "$@"}
