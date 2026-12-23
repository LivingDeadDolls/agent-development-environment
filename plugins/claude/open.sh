#!/bin/sh
# 設定と引数を付けて、新しいタブで claude を動かし、タブの番号を出す
set -eu
# 打ち込む文字にするので、シェルに特別な意味で読まれないように囲む。読みやすいように、要らないときは囲まない。
# \ も囲みの外に出す（fish は、囲みの中でも \' と \\ を特別に読む）。改行のほかの制御文字は除く（Ctrl-C は、囲んでいても行を打ち切り、続きがコマンドとして実行される。タブは補完になる）
quote() {
  case $1 in
    "" | *[!A-Za-z0-9_./:@+-]*)
      printf "'%s'" "$(printf %s "$1" | tr '\t' ' ' | tr -d '\000-\011\013-\037\177' | sed "s/['\\\\]/'\\\\&'/g")"
      ;;
    *) printf %s "$1" ;;
  esac
}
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
# 利用者の ~/.claude には書かず、このセッションだけにフックを足す
[ "$PLUGIN_NOTIFY" = false ] || option --plugin-dir "$(cd "$(dirname "$0")" && pwd)/notify"
for word in "$@"; do command="$command $(quote "$word")"; done

tab=$("$TASK_CLI" tab open)
"$TASK_CLI" tab send "$tab" "$command" --enter
"$TASK_CLI" tab focus "$tab"
echo "$tab"
