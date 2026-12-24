# 入っている claude を探し、$claude に入れる。タブを開かずに claude に聞くスクリプトが、初めに読み込む
home() {
  case $1 in
    "~" | "~/"*) printf %s "$HOME${1#?}" ;;
    *) printf %s "$1" ;;
  esac
}

claude=$(home "$PLUGIN_COMMAND")
# スクリプトの PATH には、利用者が .zshrc などで足した場所が無い
[ -n "$claude" ] || claude=$(PATH="$HOME/.local/bin:$PATH" && command -v claude) || {
  # パイプで受けると、.zshrc が裏に残したもの（&）が終わるまで戻らない
  found=$(mktemp)
  "$SHELL" -lic 'command -v claude' > "$found" 2>/dev/null || :
  claude=$(tail -n 1 "$found")
  rm "$found"
}
[ -z "$PLUGIN_CONFIG_DIR" ] || export CLAUDE_CONFIG_DIR="$(home "$PLUGIN_CONFIG_DIR")"
export CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1
