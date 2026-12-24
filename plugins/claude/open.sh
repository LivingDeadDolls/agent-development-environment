#!/bin/sh
# 設定と引数を付けて、新しいタブで claude を動かし、タブの番号を出す。
# FOLDER があれば、そのフォルダで動かす。INTO があれば、新しいタブではなく、そのタブで動かす
set -eu
# 打ち込む文字にするので、シェルに特別な意味で読まれないように囲む
quote() { "$TASK_CLI" quote "$@"; }
# 囲むと ~ が効かないので、先に直す
path() {
  case $1 in
    "~" | "~/"*) quote "$HOME${1#?}" ;;
    *) quote "$1" ;;
  esac
}
# 値が空でなければ、引数を足す
option() { [ -z "$2" ] || command="$command $1 $(quote "$2")"; }

command=claude
[ -z "$PLUGIN_COMMAND" ] || command=$(path "$PLUGIN_COMMAND")
[ -z "$PLUGIN_CONFIG_DIR" ] || command="CLAUDE_CONFIG_DIR=$(path "$PLUGIN_CONFIG_DIR") $command"
# 利用者が引数として書いたものなので、囲まない
[ -z "$PLUGIN_ARGS" ] || command="$command $PLUGIN_ARGS"
option --model "$PLUGIN_MODEL"
option --permission-mode "$PLUGIN_PERMISSION_MODE"
option --effort "$PLUGIN_EFFORT"
[ $# = 0 ] || command="$command $(quote "$@")"
[ -z "${FOLDER-}" ] || command="cd $(quote "$FOLDER") && $command"

tab=${INTO:-$("$TASK_CLI" tab open)}
# 打ち込む前に、前に出す。シェルの起動を待つ間に、ほかのタスクへ移った利用者を引き戻さない。
# 中のターミナルから呼ばれたときは、使っているタブを前に出したままにする。ほかのエージェントが呼んだときに替えると、打っている続きが新しいタブに入る
[ -n "${TASK_TAB-}${INTO-}" ] || "$TASK_CLI" tab focus "$tab"
# 先に打たれていた文字を、⌃U で消す。残すと、コマンドの前に混ざって動かない
"$TASK_CLI" tab send "$tab" "$(printf '\025')$command" --enter
echo "$tab"
