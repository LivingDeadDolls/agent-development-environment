#!/bin/sh
# claude の hook から、指示を送るたびに呼ばれ、最初の指示でタブの短い名前を付けてもらう（2 回目からは、アプリの側で何もしない）。
# タブの会話ではないものを除くのは、remember.sh と同じ
[ -n "${TASK_TAB-}" ] && [ "${CLAUDE_CODE_ENTRYPOINT-}" = cli ] && [ -z "${CLAUDE_JOB_DIR-}" ] || exit 0
said=$(cat)
field() { printf %s "$said" | plutil -extract "$1" raw -o - -; }
# 待たせないように、裏で動かす。出力は指示と一緒に会話に入るので、出さない
"$TASK_CLI" claude title "$(field session_id)" "$(field prompt)" < /dev/null > /dev/null 2>&1 &
