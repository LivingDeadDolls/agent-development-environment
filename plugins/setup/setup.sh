#!/bin/sh
# worktree を作ったタスクで、設定のコマンドを、新しいタブで動かす。使っているタブは、前に出たまま
set -eu
case $PLUGIN_RUN in auto | ask) ;; *) exit 0 ;; esac
[ -n "${TASK_WORKTREE-}" ] && [ -n "$PLUGIN_COMMAND" ] || exit 0
command=$PLUGIN_COMMAND
set -- "$command"
if [ "$PLUGIN_RUN" = ask ]; then
  case $TASK_LANGUAGE in
    ja) set -- "$command" 'Enter を押すと実行します（Ctrl+C で中止）' ;;
    *) set -- "$command" 'Press Enter to run (Ctrl+C to cancel)' ;;
  esac
fi
tab=$("$TASK_CLI" tab open)
"$TASK_CLI" tab send "$tab" --enter -- "sh \"\$WORKTREE_SETUP\" $("$TASK_CLI" quote "$@")"

# 終わるまで待ち、うまくいかなければ失敗にする。task add --wait が、出来事のスクリプトの終わりと成否を待つため
fail() {
  echo "$1: $command" >&2
  exit 1
}
# 待つ間に、worktree ごと消されることがある
cd /
# 何も出ていないのが、続けて何回までなら待つか。初めは、シェルの起動を待つ。始まった後は、終わる瞬間に 1 回だけ見えることがある
idle=0 most=60
while :; do
  sleep 1
  case $("$TASK_CLI" tab list --task "$TASK_ID" --json | tr '}' '\n' | grep -F "\"tab\":\"$tab\"") in
    '') fail 'the tab was closed' ;;
    *'"result":"done"'*) exit 0 ;;
    *'"result":"error"'*) fail 'failed' ;;
    *'"status":null'*) [ $((idle += 1)) -lt $most ] || fail 'canceled' ;;
    *) idle=0 most=3 ;;
  esac
done
