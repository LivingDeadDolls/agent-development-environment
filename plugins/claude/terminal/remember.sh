#!/bin/sh
# claude の hook から呼ばれ、このタブの会話を、アプリの側に覚えさせる。引数に end があれば、忘れさせる（利用者が自分で終えたとき。
# 端末ごと止まったときは忘れないので、後で再開できる）。
# -p で動かしたものと、裏で動くもの（--bg）は、環境変数を受け継いでいるだけで、タブの会話ではない
[ -n "${TASK_TAB-}" ] && [ "${CLAUDE_CODE_ENTRYPOINT-}" = cli ] && [ -z "${CLAUDE_JOB_DIR-}" ] || exit 0
said=$(cat)
field() { printf %s "$said" | plutil -extract "$1" raw -o - -; }
# 設定ディレクトリは、どのアカウントで動いているか。再開と分岐で、同じアカウントを使う
if [ "${1-}" = end ]; then set --; else set -- "$(field session_id)" "$(field cwd)" "${CLAUDE_CONFIG_DIR-}"; fi
# tmux や、エディターの中のターミナルは、環境変数を受け継いでいるだけで、タブの前面にいるのは別のもの。タブに名前を出さない
[ $# = 0 ] || [ -z "${TMUX-}${STY-}${ZELLIJ-}${TERM_PROGRAM-}" ] || set -- "$@" inside
# 出力は会話に入り、失敗は claude の画面に出る。アプリを終えているだけのこともあるので、どちらも出さない
"$TASK_CLI" claude remember "$@" > /dev/null 2>&1 || :
