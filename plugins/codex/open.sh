#!/bin/sh
# 設定と引数を付けて、新しいタブで codex を動かし、タブの番号を出す。
# FOLDER があれば、そのフォルダで動かす
set -eu
. "$(dirname "$0")/accounts.sh"
# 打ち込む文字にするので、シェルに特別な意味で読まれないように囲む。囲むと ~ が効かないので、パスは先に直す（home）
quote() { "$TASK_CLI" quote "$@"; }
# 値が空でなければ、引数を足す
option() { [ -z "$2" ] || command="$command $1 $(quote "$2")"; }

command=codex
[ -z "$PLUGIN_COMMAND" ] || command=$(quote "$(home "$PLUGIN_COMMAND")")
dir=$(home "$PLUGIN_CONFIG_DIR")
if [ -n "$dir" ]; then
  # 無いフォルダを渡すと、codex は起動しない。登録したばかりのアカウントでも、開いてログインできるように作る
  case $dir in
    /*)
      mkdir -p -m 700 "$dir"
      # 入力欄の下に何を表示するかも、切り替えた後の設定で決める
      perl "$(dirname "$0")/share.pl" "$dir"
      ;;
  esac
  command="CODEX_HOME=$(quote "$dir") $command"
fi
# 付けないと、どのタブの codex も、最初のタブの環境変数でコマンドを動かす（裏の 1 つのサーバーが、まとめて動かすため）。
# 中から $TASK_CLI を呼ぶと、違うタブを操作してしまう
command="$command --no-daemon"
# 入力欄の下は、モデルと会話の ID にする。会話の名前は見出しに、場所はサイドパネルに出る。自分で決めてあれば、それに従う
grep -qs '^ *\(tui\.\)\{0,1\}status_line *=' "${dir:-${CODEX_HOME:-$HOME/.codex}}/config.toml" ||
  option -c 'tui.status_line=["model-with-reasoning","thread-id"]'
# 利用者が引数として書いたものなので、囲まない
[ -z "$PLUGIN_ARGS" ] || command="$command $PLUGIN_ARGS"
option --model "$PLUGIN_MODEL"
option --sandbox "$PLUGIN_SANDBOX"
option --ask-for-approval "$PLUGIN_APPROVAL"
option -c "${PLUGIN_REVIEWER:+approvals_reviewer=$PLUGIN_REVIEWER}"
# effort だけの引数は無い。-c は非推奨という警告が出るが、効く（openai/codex の Issue 69094）
option -c "${PLUGIN_EFFORT:+model_reasoning_effort=$PLUGIN_EFFORT}"
# 会話を覚える hook。利用者の ~/.codex には書かずに、引数で渡す。初めの 1 回は、codex が中身を見せて、信頼するかを聞く
# （信頼は、この文のハッシュで codex が覚える。変えると、また聞かれるので、変わるものを入れない）
if [ "$PLUGIN_REMEMBER" = true ]; then
  hook='"$TASK_CLI" codex remember "${CODEX_HOME-}" "$PPID" "$(cat)" > /dev/null 2>&1 || :'
  for event in SessionStart SessionEnd; do
    option -c "hooks.$event=[{hooks=[{type=\"command\",command='$hook',timeout=3}]}]"
  done
fi
[ $# = 0 ] || command="$command $(quote "$@")"
[ -z "${FOLDER-}" ] || command="cd $(quote "$FOLDER") && $command"

tab=$("$TASK_CLI" tab open)
# 打ち込む前に、前に出す。シェルの起動を待つ間に、ほかのタスクへ移った利用者を引き戻さない。
# 中のターミナルから呼ばれたときは、使っているタブを前に出したままにする。ほかのエージェントが呼んだときに替えると、打っている続きが新しいタブに入る
[ -n "${TASK_TAB-}" ] || "$TASK_CLI" tab focus "$tab"
# 先に打たれていた文字を、⌃U で消す。残すと、コマンドの前に混ざって動かない
"$TASK_CLI" tab send "$tab" "$(printf '\025')$command" --enter
show_account "$tab" "$dir"
echo "$tab"
