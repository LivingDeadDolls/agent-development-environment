#!/bin/sh
# アカウントの設定ディレクトリ（引数）の中の設定を、「アカウントごとの設定」（PLUGIN_ACCOUNT_SETTINGS）のとおりにする。
# shared なら、普段のログインのもの（~/.claude）へのリンクを置く。元からあったものは、消さずに .own に移しておく。
# separate なら、リンクを外し、.own のものを戻す。
# ログイン情報（.claude.json と、キーチェーンか .credentials.json）、会話の記録、メモリには触らない。
# skills の中の synced と .trash は、claude.ai のアカウントから届くもので、中身がアカウントごとに違うので、共有しない
set -eu
# 続けて起動されたとき、片方が途中の形を見ないように
[ -n "${LOCKED-}" ] || exec env LOCKED=1 lockf -k "$TASK_PLUGIN_DATA/share.lock" "$0" "$@"
dir=$1
shared=$HOME/.claude
own=$dir/.own

# 上書きせずに移す。もうあれば、番号を付ける
move() {
  to=$2 n=1
  while [ -e "$to" ] || [ -L "$to" ]; do
    to=$2.$n
    n=$((n + 1))
  done
  mv "$1" "$to"
}
there() { [ -e "$1" ] || [ -L "$1" ]; }
# このスクリプトが置いたリンクか
ours() { [ -L "$1" ] && case $(readlink "$1") in "$shared"/*) ;; *) return 1 ;; esac; }

# 設定の名前を 1 つずつ、$1 の関数に渡す。skills は、中の 1 つずつ
each() {
  for name in CLAUDE.md rules settings.json keybindings.json themes commands agents output-styles workflows; do "$1" "$name"; done
  for at in "$dir/skills" "$own/skills" "$shared/skills"; do
    [ ! -d "$at" ] || ls "$at"
  done | sort -u | while IFS= read -r name; do
    [ "$name" = synced ] || "$1" "skills/$name"
  done
}

set_aside() {
  if there "$dir/$1" && ! ours "$dir/$1"; then move "$dir/$1" "$own/$1"; fi
}
link() {
  if [ -e "$shared/$1" ]; then
    # 共有を始めた後に、リンクが普通のファイルに置き換わっていたら、それも残す
    set_aside "$1"
    there "$dir/$1" || ln -s "$shared/$1" "$dir/$1"
  elif ours "$dir/$1"; then
    rm "$dir/$1"
  fi
}
restore() {
  ! ours "$dir/$1" || rm "$dir/$1"
  there "$own/$1" || return 0
  ! there "$dir/$1" || move "$dir/$1" "$dir/$1"
  mv "$own/$1" "$dir/$1"
}

if [ "$PLUGIN_ACCOUNT_SETTINGS" = shared ]; then
  mkdir -p "$dir/skills"
  # 初めて共有するときは、~/.claude に無いものも移す（あると、そのアカウントでだけ効く）
  first=
  [ -d "$own" ] || first=1
  mkdir -p "$own/skills"
  [ -z "$first" ] || each set_aside
  each link
elif [ -d "$own" ]; then
  mkdir -p "$dir/skills"
  each restore
  # 空なら片付ける。番号を付けて残したものがあれば、そのままにする
  rmdir "$own/skills" "$own" 2> /dev/null || :
fi
