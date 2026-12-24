#!/bin/sh
# worktree を作ったタスクで、設定のコマンドか、リポジトリの .worktreesetup を、新しいタブで動かす。使っているタブは、前に出たまま。
# リポジトリのファイルは、ほかの人が書いたものかもしれない。初めてのときと中身が変わったときは、見せて、許可されてから動かす
set -eu
case $PLUGIN_RUN in auto | ask) ;; *) exit 0 ;; esac
[ -n "${TASK_WORKTREE-}" ] || exit 0
files=
if [ -n "$PLUGIN_COMMAND" ]; then
  # 自分で決めたプロジェクトでは、リポジトリのファイルは使わない
  command=$PLUGIN_COMMAND
else
  # リポジトリの中のフォルダがプロジェクトでも、ファイルは、リポジトリの一番上にある
  up=$(git rev-parse --show-cdup)
  review() { [ ! -f "$up$1" ] || "${0%/*}/trust.sh" --check "$up$1" || files="$files $up$1"; }
  # 毎回確認するなら、許可してあっても見せる
  if [ "$PLUGIN_RUN" = ask ] && [ -f "$up.worktreesetup" ]; then files=" $up.worktreesetup"; else review .worktreesetup; fi
  review .worktreecleanup
  if [ -f "$up.worktreesetup" ]; then
    command="${up:+cd $up && }sh -e .worktreesetup"
  elif [ -n "$files" ]; then
    # 消す前のものだけなら、許可するかを聞くだけ
    command=":$files"
  else
    exit 0
  fi
fi
set -- "$command"
if [ "$PLUGIN_RUN" = ask ]; then
  case $TASK_LANGUAGE in
    ja) set -- "$command" 'Enter を押すと実行します（Ctrl+C で中止）' $files ;;
    *) set -- "$command" 'Press Enter to run (Ctrl+C to cancel)' $files ;;
  esac
elif [ -n "$files" ]; then
  case $TASK_LANGUAGE in
    ja) set -- "$command" 'Enter を押すと、中身が変わるまで許可します（Ctrl+C で中止）' $files ;;
    *) set -- "$command" 'Press Enter to allow this until it changes (Ctrl+C to cancel)' $files ;;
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
    # 更新した直後など、前の版の端末ホストからは、result が返らない
    *'"result":"done"'* | *'"status":"done"'*) exit 0 ;;
    *'"result":"error"'* | *'"status":"error"'*) fail 'failed' ;;
    *'"status":null'*) [ $((idle += 1)) -lt $most ] || fail 'canceled' ;;
    *) idle=0 most=3 ;;
  esac
done
