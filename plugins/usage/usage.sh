#!/bin/sh
# Claude Code と Codex の使用量を、サイドバーの行にして出す。会話はしない。
# タスクを切り替えるたびに呼ばれるので、調べた結果（取れなかったことも）を保存しておき、4 分より新しければ、それを出す
set -eu
cd "$(dirname "$0")"

# 実行ファイルと設定ディレクトリは、claude と codex のプラグインの設定に合わせる。タスクのプロジェクトだけの値があれば、そちら
settings=$("$TASK_CLI" config list)
if [ -n "${TASK_ID-}" ]; then
  project=$("$TASK_CLI" task list | awk -F '\t' -v id="$TASK_ID" '$1 == id { print $2 }')
  settings=$("$TASK_CLI" config list --project "$project" || :; printf '%s\n' "$settings")
fi
setting() { printf '%s\n' "$settings" | awk -F '\t' -v key="plugins.$1.$2" '$1 == key { print $2; exit }'; }
home() {
  case $1 in
    "~" | "~/"*) printf %s "$HOME${1#?}" ;;
    *) printf %s "$1" ;;
  esac
}

# 入っているコマンドを探す。スクリプトの PATH には、利用者が .zshrc などで足した場所が無い
find_command() {
  PATH="$HOME/.local/bin:$PATH" && command -v "$1" || {
    # パイプで受けると、.zshrc が裏に残したもの（&）が終わるまで戻らない
    found=$(mktemp)
    "$SHELL" -lic "command -v $1" > "$found" 2> /dev/null || :
    tail -n 1 "$found"
    rm "$found"
  }
}

# 使用量を聞く。引数は、コマンドの場所。返事が無ければ、何も出さない
ask_claude() {
  # フックと MCP サーバーを動かさず、会話も残さない。skip_behaviors が無いと、過去の会話を全部調べて、30 秒ほどかかる
  echo '{"type":"control_request","request_id":"usage","request":{"subtype":"get_usage","skip_behaviors":true}}' |
    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1 perl ask.pl '"control_response"' "$1" -p \
      --setting-sources user --settings '{"disableAllHooks":true}' --strict-mcp-config --no-session-persistence \
      --input-format stream-json --output-format stream-json --verbose
}
ask_codex() {
  printf '%s\n' '{"id":1,"method":"initialize","params":{"clientInfo":{"name":"usage","title":null,"version":"1.0.0"},"capabilities":null}}' \
    '{"method":"initialized"}' '{"id":2,"method":"account/rateLimits/read","params":{"excludeResetCreditDetails":true}}' |
    perl ask.pl '"id":2\b' "$1" app-server
}

# 引数は、コマンドの名前と、設定ディレクトリを渡す環境変数の名前
rows() {
  place=$(setting "$1" config_dir)
  saved=$TASK_PLUGIN_DATA/$1-$TASK_LANGUAGE-$(printf %s "$place" | cksum | cut -d ' ' -f 1)
  if [ -z "$(find "$saved" -mmin -4 2> /dev/null)" ]; then
    program=$(home "$(setting "$1" command)")
    [ -n "$program" ] || program=$(find_command "$1")
    new=$(mktemp "$saved.XXXXXX")
    (
      [ -x "$program" ] || { echo missing && exit; }
      [ -z "$place" ] || export "$2=$(home "$place")"
      # npm で入れたものは、隣にある node で動く
      PATH="$(dirname "$program"):$PATH"
      "ask_$1" "$program" 2> /dev/null
    ) | osascript -l JavaScript rows.js "$1" "$place" "$(setting "$1" accounts)" "$TASK_LANGUAGE" > "$new"
    mv "$new" "$saved"
  fi
  cat "$saved"
}

[ "$PLUGIN_CLAUDE" = false ] || rows claude CLAUDE_CONFIG_DIR
[ "$PLUGIN_CODEX" = false ] || rows codex CODEX_HOME
