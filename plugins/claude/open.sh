#!/bin/sh
# 設定と引数を付けて、新しいタブで claude を動かし、タブの番号を出す。
# FOLDER があれば、そのフォルダで動かす。INTO があれば、新しいタブではなく、そのタブで動かす
set -eu
. "$(dirname "$0")/accounts.sh"
# 打ち込む文字にするので、シェルに特別な意味で読まれないように囲む。囲むと ~ が効かないので、パスは先に直す（home）
quote() { "$TASK_CLI" quote "$@"; }
# 値が空でなければ、引数を足す
option() { [ -z "$2" ] || command="$command $1 $(quote "$2")"; }

command=claude
[ -z "$PLUGIN_COMMAND" ] || command=$(quote "$(home "$PLUGIN_COMMAND")")
dir=$(home "$PLUGIN_CONFIG_DIR")
[ -z "$dir" ] || command="CLAUDE_CONFIG_DIR=$(quote "$dir") $command"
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
# 再開先では、タブの一覧を見た後に別のコマンドが動き始めていないか、送る直前にも確かめる
"$TASK_CLI" tab send "$tab" "$(printf '\025')$command" --enter ${INTO:+--if-idle}
show_account "$tab" "$dir"
echo "$tab"
