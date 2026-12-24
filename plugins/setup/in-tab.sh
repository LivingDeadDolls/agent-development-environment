#!/bin/sh
# タブの中で、<コマンド> を利用者のシェルで動かし、確認待ち・作業中・完了・エラーの印を付ける（OSC 7501。説明は base64）。
# 使い方: in-tab.sh <コマンド> [<聞く文> [<リポジトリのファイル>…]]
# <聞く文> があれば、Enter を押されるまで待つ。<リポジトリのファイル> は、中身を見せて、Enter を押されたら許可したと覚える
command=$1 ask=${2-}
said=$(printf %s "$command" | base64 | tr -d '\n')
mark() { printf '\033]7501;state=%s:msg=%s\033\\' "$1" "$said"; }
if [ -n "$ask" ]; then
  shift 2
  mark blocked
  while :; do
    shown=$([ $# = 0 ] || cat "$@" | shasum)
    # 1 画面に収まらなければ、先頭から順に見せる。行番号と、端末を操る文字の印が付くので、空行などで隠せない
    for file; do printf '\n[%s]\n' "$file" && env -u LESS less -FLMNX "$file" || exit; done
    # 見る前に押されていた Enter を、答えにしない
    perl -MPOSIX -e 'tcflush(0, TCIFLUSH)'
    printf '\n%s ' "$ask"
    read -r answer && [ -z "$answer" ] || exit
    # 見せている間に変わっていたら、見せ直す
    [ "$([ $# = 0 ] || cat "$@" | shasum)" != "$shown" ] || break
  done
  [ $# = 0 ] || "$TASK_CLI" setup trust "$@" || exit
fi
mark working
# このタブで動いているシェル。$SHELL とは違うことがある（.zshrc の終わりで、別のシェルに替えているなど）。
# 同じなら、PATH に無くても動くように、$SHELL を使う
shell=$(ps -o comm= -p $PPID)
shell=${shell#-}
[ "${shell##*/}" != "${SHELL##*/}" ] || shell=$SHELL
"$shell" -lic "$command" && mark done || {
  code=$?
  mark error
  exit $code
}
