#!/bin/sh
# 引数を付けて、新しいタブで claude を動かす
set -eu
# 打ち込む文字にするので、シェルに特別な意味で読まれないように囲む
quote() { printf %s "$1" | sed "s/'/'\\\\''/g; 1s/^/'/; \$s/\$/'/"; }

command=claude
[ -z "$PLUGIN_MODEL" ] || command="$command --model $(quote "$PLUGIN_MODEL")"
for word in "$@"; do command="$command $(quote "$word")"; done

tab=$("$TASK_CLI" tab open)
"$TASK_CLI" tab send "$tab" "$command" --enter
"$TASK_CLI" tab focus "$tab"
echo "$tab"
