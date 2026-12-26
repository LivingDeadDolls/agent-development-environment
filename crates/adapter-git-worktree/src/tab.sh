#!/bin/sh
# 新しいタブの、最初のプログラム。worktree を作ったときのコマンドを動かし、終わったら、利用者のシェルに替わる。
# 開いたシェルに打ち込むと、このスクリプトの呼び方まで見えてしまう。渡すもの（SETUP_…）は scripts.rs
if [ "${1-}" != job ]; then
  # 打ったコマンドと同じに、前面の仕事にする。Ctrl+C で止めても、タブは残る
  set -m
  /bin/sh "$0" job
  export SHELL="$SETUP_SHELL"
  # ここからは、出来事のスクリプトが頼んだものではなく、利用者が打ち込むコマンド
  unset TASK_BY
  unset SETUP_SHELL SETUP_TITLE SETUP_FOLDER SETUP_COMMAND SETUP_FILES SETUP_ASK SETUP_REPOSITORY SETUP_ALLOWED
  exec "$SHELL" -l
fi

# 中断すると、替わった後のシェルからは再開できない
trap '' TSTP
cd "$SETUP_FOLDER" || exit
if [ -n "$SETUP_FILES" ]; then title=$SETUP_FILES; else title=$SETUP_COMMAND; fi
said=$(printf %s "$title" | base64 | tr -d '\n')
# 確認待ち・作業中・完了・エラーの印（OSC 7501。説明は base64）
mark() { printf '\033]7501;state=%s:msg=%s\033\\' "$1" "$said"; }
heading() { printf '\033[1;36m%s\033[m\n' "$1"; }
# 許可の名前。リポジトリの場所と、ファイルの名前と中身から決まる（scripts.rs の `mark` と同じ）。中身が変わると、許可していないことになる
names() { for file in $SETUP_FILES; do { printf '%s\n' "$SETUP_REPOSITORY" "$file" && cat "$file"; } | shasum -a 256 | cut -c 1-64; done; }

printf '\033]2;%s\033\\' "$SETUP_TITLE"
if [ -z "$SETUP_ASK" ]; then
  heading "\$ $SETUP_COMMAND"
else
  mark blocked
  while :; do
    shown=$(names)
    [ -n "$SETUP_FILES" ] || heading "\$ $SETUP_COMMAND"
    # 1 画面に収まらなければ、先頭から順に見せる。行番号と、端末を操る文字の印が付くので、空行などで隠せない
    for file in $SETUP_FILES; do
      heading "$file"
      env -u LESS less -FLMNX "$file" || exit
      echo
    done
    # 見る前に押されていた Enter を、答えにしない
    perl -MPOSIX -e 'tcflush(0, TCIFLUSH)'
    on=$(printf '\033[1;36m') off=$(printf '\033[m')
    printf '%s ' "$SETUP_ASK" | sed -E "s/(Enter|Ctrl\+C)/$on&$off/g"
    read -r answer && [ -z "$answer" ] || exit
    # 見せている間に変わっていたら、見せ直す
    [ "$(names)" != "$shown" ] || break
  done
  # 毎回確認するときも、消す前のものは、ここでの許可で動く
  for name in $shown; do : > "$SETUP_ALLOWED/$name" || exit; done
fi

if [ -n "$SETUP_COMMAND" ]; then
  mark working
  command=$SETUP_COMMAND
  export SHELL="$SETUP_SHELL"
  unset SETUP_SHELL SETUP_TITLE SETUP_FOLDER SETUP_COMMAND SETUP_FILES SETUP_ASK SETUP_REPOSITORY SETUP_ALLOWED
  # 利用者の .zshrc などで足した PATH を使えるように
  "$SHELL" -lic "$command" || {
    code=$?
    mark error
    exit $code
  }
fi
mark done
