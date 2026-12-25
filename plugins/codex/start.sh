#!/bin/sh
# 新しいタブで codex を起動し、タブの番号を出す。引数があれば、最初の指示として渡す。--account <名前かメールアドレス> を先に付けると、そのアカウントで動かす
set -eu
here=$(dirname "$0")
. "$here/accounts.sh"
[ -n "$chosen" ] || inherit
# 「review」のような 1 語の指示は、codex のサブコマンドとして読まれる。1 つだけなら、-- で区切る
if [ $# = 1 ]; then
  case $1 in
    -*) ;;
    *) set -- -- "$1" ;;
  esac
fi
exec "$here/open.sh" "$@"
