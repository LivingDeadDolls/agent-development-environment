#!/bin/sh
# 会話の画面の相手をする。入っている claude を、ACP のアダプター（npm の部品。版は acp/package-lock.json で決めてある）から動かす。
# 引数が setup なら、アダプターをインストールする（利用者が画面で押したときだけ呼ばれる）。
# 始められなければ、理由を標準エラー出力に書く。終了コードが 3 なら、アプリが「インストール」のボタンを出す
set -eu
if [ -z "${INSIDE-}" ]; then
  # 利用者のシェルの環境変数で動かす。node を見つけるのと、claude が中で動かすコマンドのため。
  # .zshrc などが何かを出したり読んだりしても、やりとりに混ざらないように、標準入出力は 3〜5 番に逃がしておく
  export INSIDE=1
  exec 3>&1 4<&0 5>&2
  exec "$SHELL" -lic "exec $("$TASK_CLI" quote "$0" "$@")" > /dev/null 2>&1 < /dev/null
fi
exec >&3 2>&5 <&4 3>&- 4<&- 5>&-
unset INSIDE
here=$(cd "$(dirname "$0")" && pwd)
home() {
  case $1 in
    "~" | "~/"*) printf %s "$HOME${1#?}" ;;
    *) printf %s "$1" ;;
  esac
}

major=$(node -p 'process.versions.node.split(".")[0]' 2> /dev/null) || major=0
[ "$major" -ge 22 ] || {
  case $TASK_LANGUAGE in
    ja) echo "Node.js 22 以降が必要です。https://nodejs.org からインストールして、もう一度お試しください" ;;
    *) echo "Node.js 22 or later is required. Install it from https://nodejs.org and try again" ;;
  esac >&2
  exit 1
}
adapter=$TASK_PLUGIN_DATA/acp-$(cksum < "$here/acp/package-lock.json" | cut -d ' ' -f 1)

if [ "${1-}" = setup ]; then
  new=$(mktemp -d "$TASK_PLUGIN_DATA/new.XXXXXX")
  trap 'rm -rf "$new"' EXIT
  cp "$here/acp/package.json" "$here/acp/package-lock.json" "$new"
  # optional を除くと、一緒に配られている claude（200 MB ほど）が入らない。入っている claude を使うので、要らない
  (cd "$new" && npm ci --omit=optional --ignore-scripts --no-audit --no-fund) >&2
  # 前の版のものは、もう使わない
  rm -rf "$TASK_PLUGIN_DATA"/acp-*
  mv "$new" "$adapter"
  exit
fi

claude=$(home "$PLUGIN_COMMAND")
[ -n "$claude" ] || claude=$(PATH="$HOME/.local/bin:$PATH" && command -v claude) || {
  case $TASK_LANGUAGE in
    ja) echo "claude が見つかりません。Claude Code をインストールするか、設定の「実行ファイルのパス」に入力してください" ;;
    *) echo "Can't find claude. Install Claude Code, or enter the “Path to the executable” in Settings" ;;
  esac >&2
  exit 1
}
[ -d "$adapter" ] || {
  case $TASK_LANGUAGE in
    ja) echo "Claude Code と会話するには、追加の部品が必要です（npm の @agentclientprotocol/claude-agent-acp）" ;;
    *) echo "Chatting with Claude Code needs an extra component (@agentclientprotocol/claude-agent-acp from npm)" ;;
  esac >&2
  exit 3
}
[ -z "$PLUGIN_CONFIG_DIR" ] || export CLAUDE_CONFIG_DIR="$(home "$PLUGIN_CONFIG_DIR")"

# 設定の値で始める。名前が違うのは manual だけ
mode=$PLUGIN_PERMISSION_MODE
[ "$mode" != manual ] || mode=default
options=
option() {
  case $2 in
    "") ;;
    *[!A-Za-z0-9._:/@+[\]-]*)
      case $TASK_LANGUAGE in
        ja) echo "使えない設定の値です: $2" ;;
        *) echo "This setting can't be used: $2" ;;
      esac >&2
      exit 1
      ;;
    *) options="$options${options:+,}\"$1\":\"$2\"" ;;
  esac
}
option mode "$mode"
option model "$PLUGIN_MODEL"
option effort "$PLUGIN_EFFORT"
[ -z "$options" ] || echo "{\"jsonrpc\":\"2.0\",\"method\":\"_options\",\"params\":{$options}}"
# アダプターには、コマンドの引数を渡せない。黙って無視せず、会話の中で知らせる
case $TASK_LANGUAGE in ja) name='追加の引数' ;; *) name='Additional arguments' ;; esac
args=$(printf %s "$PLUGIN_ARGS" | tr -d '[:cntrl:]' | sed 's/[\\"]/\\&/g')
[ -z "$args" ] || printf '{"jsonrpc":"2.0","method":"_options","params":{"%s":"%s"}}\n' "$name" "$args"
CLAUDE_CODE_EXECUTABLE=$claude exec node "$adapter/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"
