#!/bin/sh
# 入っている codex に、選べるものを聞く。引数は、設定の項目（model か effort）。/model の一覧と同じもの。
# 一覧は codex が保存していて、すぐ返る。つながらないときは、codex に入っている一覧が返る
set -eu
here=$(cd "$(dirname "$0")" && pwd)
home() {
  case $1 in
    "~" | "~/"*) printf %s "$HOME${1#?}" ;;
    *) printf %s "$1" ;;
  esac
}

codex=$(home "$PLUGIN_COMMAND")
# スクリプトの PATH には、利用者が .zshrc などで足した場所が無い
[ -n "$codex" ] || codex=$(PATH="$HOME/.local/bin:$PATH" && command -v codex) || {
  # パイプで受けると、.zshrc が裏に残したもの（&）が終わるまで戻らない
  found=$(mktemp)
  "$SHELL" -lic 'command -v codex' > "$found" 2>/dev/null || :
  codex=$(tail -n 1 "$found")
  rm "$found"
}
[ -z "$PLUGIN_CONFIG_DIR" ] || export CODEX_HOME="$(home "$PLUGIN_CONFIG_DIR")"
# npm で入れた codex は、隣にある node で動く
export PATH="$(dirname "$codex"):$PATH"

cd /
# 返事が無ければ、20 秒であきらめる
perl -e 'alarm 20; exec @ARGV' "$codex" debug models | osascript -l JavaScript "$here/choices.js" "$1" "$PLUGIN_MODEL"
