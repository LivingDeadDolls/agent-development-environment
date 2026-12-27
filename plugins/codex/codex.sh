# accounts.sh を読み込んだ後で、タブを開かずに使う codex を探す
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
