#!/bin/sh
# open.sh が開いたタブの中で、エディターに替わる。引数は、開くものを書いたファイル（エディター・行・桁・パスを、この順に 1 行ずつ）。
set -eu
# 1 度だけ使うもの。履歴からもう一度動かされたときは、もう無い
[ -e "$1" ] || exit 1
{
  read -r editor
  read -r line
  read -r column
  # 名前に改行が入っていても、続きを行の番号とみなさないように、最後に置いてある
  path=$(cat)
} < "$1"
rm "$1"
exec "$editor" ${line:+"+call cursor($line, ${column:-1})"} "$path"
