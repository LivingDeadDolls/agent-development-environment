#!/bin/sh
# 入っている claude に、選べるものを聞く。引数は、設定の項目（model か effort）。/model の一覧と同じもので、API は呼ばれない
set -eu
here=$(cd "$(dirname "$0")" && pwd)
home() {
  case $1 in
    "~/"*) printf %s "$HOME/${1#??}" ;;
    *) printf %s "$1" ;;
  esac
}

claude=$(home "$PLUGIN_COMMAND")
# スクリプトの PATH には、利用者が .zshrc などで足した場所が無い
[ -n "$claude" ] || claude=$(PATH="$HOME/.local/bin:$PATH" && command -v claude) ||
  claude=$("$SHELL" -lic 'command -v claude' 2>/dev/null | tail -n 1)
[ -z "$PLUGIN_CONFIG_DIR" ] || export CLAUDE_CONFIG_DIR="$(home "$PLUGIN_CONFIG_DIR")"
export CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1

cd /
# 一覧を聞くだけなので、フックと MCP サーバーを動かさず、会話も残さない。返事が無ければ、20 秒であきらめる
echo '{"type":"control_request","request_id":"choices","request":{"subtype":"list_models"}}' |
  perl -e 'alarm 20; exec @ARGV' "$claude" -p --setting-sources user --settings '{"disableAllHooks":true}' \
    --strict-mcp-config --no-session-persistence --input-format stream-json --output-format stream-json --verbose |
  osascript -l JavaScript "$here/choices.js" "$1" "$PLUGIN_MODEL"
