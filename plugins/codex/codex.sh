# 入っている codex を探し、$codex に入れる。タブを開かずに codex に聞くスクリプトが、初めに読み込む
. "$(dirname "$0")/accounts.sh"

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
