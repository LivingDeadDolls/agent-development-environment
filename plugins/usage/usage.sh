#!/bin/sh
# Claude Code と Codex の使用量を、サイドバーの行にして出す。会話はしない。
# タスクを切り替えるたびに呼ばれるので、調べた結果を保存しておき、4 分より新しければ、それを出す
set -eu
cd "$(dirname "$0")"
# 続けて切り替えられても、1 つずつ調べる。待っていたものは、先のものが調べた結果を出す
[ "${1-}" = locked ] || exec lockf -k "$TASK_PLUGIN_DATA/lock" ./usage.sh locked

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
# ファイルが新しいか。2 つ目の引数は、何分前までを新しいとするか
recent() { [ -n "$(find "$1" -mmin "-$2" 2> /dev/null)" ]; }

# 入っているコマンドを探す。スクリプトの PATH には、利用者が .zshrc などで足した場所が無い
find_command() {
  PATH="$HOME/.local/bin:$PATH" && command -v "$1" && return
  # ログインシェルに聞くと .zshrc が動くので、見つけた場所も、見つからなかったことも、1 日覚えておく
  known=$TASK_PLUGIN_DATA/$1-command
  found=$(cat "$known" 2> /dev/null || :)
  if ! recent "$known" 1440 || { [ -n "$found" ] && [ ! -x "$found" ]; }; then
    # 別名や関数だと、場所が出ない。パイプで受けると、.zshrc が裏に残したもの（&）が終わるまで戻らない
    "$SHELL" -lic "unalias $1; unset -f $1; command -v $1" > "$known" 2> /dev/null || :
    found=$(tail -n 1 "$known")
    [ -x "$found" ] || found=
    printf '%s\n' "$found" > "$known"
  fi
  printf %s "$found"
}

# 使用量を聞く。引数は、コマンドの場所。返事が無ければ、何も出さない
ask_claude() {
  # フックと MCP サーバーを動かさず、会話も残さない。skip_behaviors が無いと、過去の会話を全部調べて、30 秒ほどかかる。
  # CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC は、使用量も取りに行かなくなるので使わない
  echo '{"type":"control_request","request_id":"usage","request":{"subtype":"get_usage","skip_behaviors":true}}' |
    DISABLE_AUTOUPDATER=1 DISABLE_TELEMETRY=1 DISABLE_ERROR_REPORTING=1 perl ask.pl '"control_response"' "$1" -p \
      --setting-sources user --settings '{"disableAllHooks":true}' --strict-mcp-config --no-session-persistence \
      --input-format stream-json --output-format stream-json --verbose
}
ask_codex() {
  printf '%s\n' '{"id":1,"method":"initialize","params":{"clientInfo":{"name":"usage","title":null,"version":"1.0.0"},"capabilities":null}}' \
    '{"method":"initialized"}' '{"id":2,"method":"account/rateLimits/read"}' |
    perl ask.pl '"id":2\b' "$1" app-server
}

# 引数は、コマンドの名前と、設定ディレクトリを渡す環境変数の名前
rows() {
  place=$(setting "$1" config_dir)
  program=$(home "$(setting "$1" command)")
  format() { osascript -l JavaScript rows.js "$1" "$place" "$(setting "$1" accounts)" "$TASK_LANGUAGE"; }
  saved=$TASK_PLUGIN_DATA/$1-$TASK_LANGUAGE-$(printf '%s\n' "$place" "$program" | cksum | cut -d ' ' -f 1)
  if ! recent "$saved" 4 && ! recent "$saved.failed" 1; then
    [ -n "$program" ] || program=$(find_command "$1")
    new=$(mktemp "$saved.XXXXXX")
    (
      [ -x "$program" ] || { echo missing && exit; }
      [ -z "$place" ] || export "$2=$(home "$place")"
      # npm で入れたものは、隣にある node で動く
      PATH="$(dirname "$program"):$PATH"
      "ask_$1" "$program" 2> /dev/null
    ) | format "$1" > "$new"
    if [ -s "$new" ]; then
      mv "$new" "$saved"
    else
      rm "$new"
      echo failed | format "$1" > "$saved.failed"
    fi
  fi
  # 一時的に取れないだけなら、前の値を 1 時間まで出し続ける
  if recent "$saved" 60; then cat "$saved"; else cat "$saved.failed"; fi
}

[ "$PLUGIN_CLAUDE" = false ] || rows claude CLAUDE_CONFIG_DIR
[ "$PLUGIN_CODEX" = false ] || rows codex CODEX_HOME
