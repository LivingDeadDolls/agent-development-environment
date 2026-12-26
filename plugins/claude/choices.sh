#!/bin/sh
# 設定の選択肢を出す。引数は、設定の項目（config_dir・account_settings・model・effort と、名前の生成に使う names_model・names_effort）。
# モデルと effort は、入っている claude に聞く。/model の一覧と同じもので、API は呼ばれない。
# 返事は保存しておき、claude の版が変わったら聞き直す。版が同じでも、ログインや claude の設定で変わるので、1 時間より古ければ、
# 保存したものを出しつつ、次のために裏で聞き直す
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ "$1" = config_dir ]; then
  . "$here/accounts.sh"
  account_rows choices
  exit
fi
if [ "$1" = account_settings ]; then
  case $TASK_LANGUAGE in
    ja) printf 'shared\t共有する\nseparate\t分ける\n' ;;
    *) printf 'shared\tShare\nseparate\tKeep separate\n' ;;
  esac
  exit
fi
. "$here/claude.sh"

# 返事が無ければ、20 秒であきらめる
ask() { perl -e 'alarm 20; exec @ARGV' "$claude" "$@"; }

cd /
now="$claude $(ask --version)"
# 使えるモデルは、アカウント（設定ディレクトリ）でも変わる
saved=$TASK_PLUGIN_DATA/models-$(printf %s "${CLAUDE_CONFIG_DIR-}" | cksum | cut -d ' ' -f 1)
renew() {
  # 一覧を聞くだけなので、フックと MCP サーバーを動かさず、会話も残さない
  answer=$(echo '{"type":"control_request","request_id":"choices","request":{"subtype":"list_models"}}' |
    ask -p --setting-sources user --settings '{"disableAllHooks":true}' --strict-mcp-config --no-session-persistence \
      --input-format stream-json --output-format stream-json --verbose | grep '"control_response"')
  # 失敗は保存しない
  case $answer in *'"models":['*) ;; *) exit 1 ;; esac
  new=$(mktemp "$saved.XXXXXX")
  printf '%s\n' "$now" "$answer" > "$new"
  mv "$new" "$saved"
}
if [ "$(head -n 1 "$saved" 2>/dev/null)" != "$now" ]; then
  renew
elif [ -n "$(find "$saved" -mmin +60)" ]; then
  renew > /dev/null 2>&1 &
fi
case $1 in names_*) model=$PLUGIN_NAMES_MODEL ;; *) model=$PLUGIN_MODEL ;; esac
osascript -l JavaScript "$here/choices.js" "${1#names_}" "$model" < "$saved"
