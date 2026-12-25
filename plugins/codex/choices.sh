#!/bin/sh
# 設定の選択肢を出す。引数は、設定の項目（config_dir・reviewer・model・effort）。
# モデルと effort は、入っている codex に聞く。/model の一覧と同じもの。
# 一覧は codex が保存していて、すぐ返る。つながらないときは、codex に入っている一覧が返る
set -eu
here=$(cd "$(dirname "$0")" && pwd)
[ "$1" != reviewer ] || {
  case $TASK_LANGUAGE in
    ja) printf 'user\t自分\nauto_review\t自動（Codex が審査）\n' ;;
    *) printf 'user\tMe\nauto_review\tAutomatic (Codex reviews)\n' ;;
  esac
  exit
}
. "$here/accounts.sh"
[ "$1" != config_dir ] || {
  adopt
  look_up
  accounts | while IFS= read -r line; do
    dir=$(home "${line%%	*}")
    used=
    [ "$(who "$dir" saved | cut -f 4)" = out ] || used=$(used "$dir" saved | fullest | meters)
    printf '%s\t%s\n' "$(shown "$line")" "$used"
  done
  exit
}

. "$here/codex.sh"
cd /
# 返事が無ければ、20 秒であきらめる
perl -e 'alarm 20; exec @ARGV' "$codex" debug models | osascript -l JavaScript "$here/choices.js" "$1" "$PLUGIN_MODEL"
