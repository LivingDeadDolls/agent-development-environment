#!/bin/sh
# 入っている claude に、選べるものを聞く。引数は、設定の項目（model か effort）。/model の一覧と同じもので、API は呼ばれない。
# 返事は保存しておき、claude の版が変わったときだけ聞き直す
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

# 返事が無ければ、20 秒であきらめる
ask() { perl -e 'alarm 20; exec @ARGV' "$claude" "$@"; }

cd /
now="$claude $(ask --version)"
# 使えるモデルは、アカウント（設定ディレクトリ）でも変わる
saved=$TASK_PLUGIN_DATA/models-$(printf %s "${CLAUDE_CONFIG_DIR-}" | cksum | cut -d ' ' -f 1)
if [ "$(head -n 1 "$saved" 2>/dev/null)" != "$now" ]; then
  # 一覧を聞くだけなので、フックと MCP サーバーを動かさず、会話も残さない
  answer=$(echo '{"type":"control_request","request_id":"choices","request":{"subtype":"list_models"}}' |
    ask -p --setting-sources user --settings '{"disableAllHooks":true}' --strict-mcp-config --no-session-persistence \
      --input-format stream-json --output-format stream-json --verbose | grep '"control_response"')
  # 失敗は保存しない
  case $answer in *'"models":['*) ;; *) exit 1 ;; esac
  new=$(mktemp "$saved.XXXXXX")
  printf '%s\n' "$now" "$answer" > "$new"
  mv "$new" "$saved"
fi
osascript -l JavaScript "$here/choices.js" "$1" "$PLUGIN_MODEL" < "$saved"
