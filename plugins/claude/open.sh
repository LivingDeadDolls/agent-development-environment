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
servers=
# ~/.claude そのものを足してあれば、共有するものは無い
if [ -n "$dir" ] && ! [ "$dir" -ef "$HOME/.claude" ]; then
  mkdir -p "$dir"
  "$(dirname "$0")/share.sh" "$dir"
  if [ "$PLUGIN_ACCOUNT_SETTINGS" = shared ]; then
    # プラグインは、フォルダごとではなく、置き場所として渡す（claude.ai のアカウントから届いたものは、分けたままになる）
    command="CLAUDE_CODE_PLUGIN_CACHE_DIR=$(quote "$HOME/.claude/plugins") $command"
    # 利用者の MCP サーバーは、ログインしている人の情報と同じファイルにあるので、リンクにできない。= でつなぐのは、後ろの指示まで値として読まれないように
    ! grep -qs '"mcpServers"' "$HOME/.claude.json" || servers=" --mcp-config=$(quote "$HOME/.claude.json")"
  fi
fi
[ -z "$dir" ] || command="CLAUDE_CONFIG_DIR=$(quote "$dir") $command"
command=$command$servers
# 利用者が引数として書いたものなので、囲まない
[ -z "$PLUGIN_ARGS" ] || command="$command $PLUGIN_ARGS"
# 見出しに出す情報は、ステータスラインとして受け取る（terminal/status.pl）。引数に --settings があれば、後のものだけが効くので、付けない。
# 中身ごとに別のファイルにする。同じファイルを書き換えると、動いている claude が読み直す
case "$PLUGIN_SESSION_INFO $PLUGIN_ARGS" in
  "false "* | *" --settings"*) ;;
  *)
    status=$(/usr/bin/perl "$(dirname "$0")/terminal/status.pl" settings "${FOLDER:-$PWD}" "$dir")
    file=$TASK_PLUGIN_DATA/status-$(printf %s "$status" | cksum | cut -d ' ' -f 1).json
    [ -e "$file" ] || {
      printf '%s\n' "$status" > "$file.$$"
      mv "$file.$$" "$file"
    }
    command="$command --settings=$(quote "$file")"
    ;;
esac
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
show_account "$tab" "$dir"
echo "$tab"
