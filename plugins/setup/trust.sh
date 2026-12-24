#!/bin/sh
# 今いるフォルダの <ファイル>… を動かしてよいと、覚える。--check <ファイル> は、覚えてあるかを終了コードで返す。
# 覚え方は、リポジトリの場所と、ファイルの名前と中身から決まる名前の、空のファイル。中身が変わると、覚えていないことになる
set -eu
mark() {
  repository=$(git rev-parse --path-format=absolute --git-common-dir)
  sum=$({ printf '%s\n' "$repository" "$1" && cat "$1"; } | shasum -a 256)
  echo "$TASK_PLUGIN_DATA/${sum%% *}"
}
if [ "$1" = --check ]; then
  [ -e "$(mark "$2")" ]
else
  for file; do
    path=$(mark "$file")
    : > "$path"
  done
fi
