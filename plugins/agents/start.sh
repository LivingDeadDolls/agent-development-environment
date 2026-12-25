#!/bin/sh
# 新しいタブでエージェントを起動し、タブの番号を出す。引数があれば、初めの指示として渡す。
# 起動のしかたは、plugin.toml の with に書いてある（AGENT_ で始まる環境変数で届く。AGENT_PROGRAM は、見つけたコマンド）
set -eu
command=$AGENT_PROGRAM
add() { [ -z "$1" ] || command="$command $1"; }

prompt=${1-}
if [ -z "$prompt" ]; then
  add "${AGENT_START-}"
  # 利用者が引数として書いたものなので、囲まない
  add "$PLUGIN_ARGS"
else
  [ -n "${AGENT_PROMPT+x}" ] || {
    case $TASK_LANGUAGE in
      ja) echo "$AGENT_PROGRAM には、初めの指示を渡せません。始めた後で、入力欄に打ってください" ;;
      *) echo "$AGENT_PROGRAM can't be started with instructions. Start it first, then type them" ;;
    esac >&2
    exit 1
  }
  # 「-」で始まる指示はオプションとして、1 語だけの指示（resume など）はサブコマンドとして、読まれることがある
  case $prompt in
    -*) prompt=" $prompt" ;;
    *[!A-Za-z0-9_-]*) ;;
    *) prompt=" $prompt" ;;
  esac
  add "${AGENT_ASK-${AGENT_START-}}"
  add "$PLUGIN_ARGS"
  add "$AGENT_PROMPT"
  if [ "$AGENT_PROMPT" = '<' ]; then
    # 前に渡したものは、もう読み終わっている
    find "$TASK_PLUGIN_DATA" -name 'prompt.*' -mtime +1 -delete
    file=$(mktemp "$TASK_PLUGIN_DATA/prompt.XXXXXX")
    printf '%s\n' "$prompt" > "$file"
    prompt=$file
  fi
  add "$("$TASK_CLI" quote "$prompt")"
fi

tab=$("$TASK_CLI" tab open)
# 打ち込む前に、前に出す。シェルの起動を待つ間に、ほかのタスクへ移った利用者を引き戻さない。
# 中のターミナルから呼ばれたときは、使っているタブを前に出したままにする
[ -n "${TASK_TAB-}" ] || "$TASK_CLI" tab focus "$tab"
# 先に打たれていた文字を、⌃U で消す。残すと、コマンドの前に混ざって動かない
"$TASK_CLI" tab send "$tab" "$(printf '\025')$command" --enter
echo "$tab"
