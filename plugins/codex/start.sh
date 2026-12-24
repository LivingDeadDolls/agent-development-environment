#!/bin/sh
# 新しいタブで codex を起動し、タブの番号を出す。引数があれば、最初の指示として渡す
set -eu
# 「review」のような 1 語の指示は、codex のサブコマンドとして読まれる。1 つだけなら、-- で区切る
if [ $# = 1 ]; then
  case $1 in
    -*) ;;
    *) set -- -- "$1" ;;
  esac
fi
exec "$(dirname "$0")/open.sh" "$@"
