#!/bin/sh
# タブの中で、<コマンド> を利用者のシェルで動かし、確認待ち・作業中・完了・エラーの印を付ける（OSC 7501。説明は base64）。
# 使い方: in-tab.sh <コマンド> [<聞く文>]。<聞く文> があれば、Enter を押されるまで待つ
command=$1 ask=${2-}
said=$(printf %s "$command" | base64 | tr -d '\n')
mark() { printf '\033]7501;state=%s:msg=%s\033\\' "$1" "$said"; }
if [ -n "$ask" ]; then
  mark blocked
  # 見る前に押されていた Enter を、答えにしない
  perl -MPOSIX -e 'tcflush(0, TCIFLUSH)'
  printf '\n%s ' "$ask"
  read -r answer && [ -z "$answer" ] || exit
fi
mark working
# このタブで動いているシェル。$SHELL とは違うことがある（.zshrc の終わりで、別のシェルに替えているなど）
shell=$(ps -o comm= -p $PPID)
"${shell#-}" -lic "$command" && mark done || {
  code=$?
  mark error
  exit $code
}
