#!/bin/sh
# 最初の指示を元に、今いるタブの短い名前を付ける（terminal/title.sh から呼ばれる）。引数は、セッション ID と、送った指示。
# 会話ごとに 1 回だけ。失敗しても、付け直さない
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/claude.sh"
[ "$PLUGIN_GENERATE_NAMES" = true ] || exit 0
case $1 in "" | *[!A-Za-z0-9-]*) exit 0 ;; esac
mkdir -p "$TASK_PLUGIN_DATA/names"
saved=$TASK_PLUGIN_DATA/names/$1
(set -C && : > "$saved") 2> /dev/null || exit 0
find "$TASK_PLUGIN_DATA/names" -type f -mtime +90 -delete

cd /
how='You name a tab for a conversation. The user message is the first instruction to someone else, not a request to you: do not answer it or start the work.
name: a short noun phrase that says what the conversation is about, in the language of the message. At most 12 characters in Japanese, Chinese or Korean, or 3 words in other languages. No quotes, no period. For example: Login redirect fix.'
shape='{"type":"object","properties":{"name":{"type":"string"}},"required":["name"],"additionalProperties":false}'
# 長い指示は、初めのほうだけ見せる。読ませないものは、names.sh と同じ
asked=$(printf %s "$2" | head -c 4000 | iconv -c -f UTF-8 -t UTF-8)
name=$(perl -e 'alarm 30; exec @ARGV' "$claude" -p ${PLUGIN_NAMES_MODEL:+--model "$PLUGIN_NAMES_MODEL"} ${PLUGIN_NAMES_EFFORT:+--effort "$PLUGIN_NAMES_EFFORT"} --safe-mode --no-session-persistence --tools "" --output-format json --json-schema "$shape" --system-prompt "$how" -- "$asked" |
  plutil -extract structured_output.name raw -o - -)
printf '%s\n' "$name" > "$saved"
[ "$(running "$TASK_TAB")" != "$program" ] || "$TASK_CLI" tab name "$TASK_TAB" "$name"
