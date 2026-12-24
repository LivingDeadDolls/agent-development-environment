#!/bin/sh
# 選んだエディターで、ファイルかフォルダを開く。引数は、絶対パスと、行と桁（無いことがある）。0 以外で終わると、アプリが自分で開く（文字のファイルは中のエディター、ほかは既定のアプリ）
set -eu
here=$(cd "$(dirname "$0")" && pwd)
[ -n "$PLUGIN_APP" ] || exit 1
# 画像などは、エディターでは読めない（空のファイルも、file は binary と答える）
[ -d "$1" ] || [ ! -s "$1" ] || [ "$(file -b --mime-encoding "$1")" != binary ] || exit 1

# ターミナルで使うものは、新しいタブで動かす。パスは、利用者のシェルに読ませずに、ファイルで渡す（tab.sh が読む）
case $PLUGIN_APP in
  vim | nvim)
    file=$(mktemp "$TASK_PLUGIN_DATA/open.XXXXXX")
    printf '%s\n' "$PLUGIN_APP" "${2-}" "${3-}" "$1" > "$file"
    tab=$("$TASK_CLI" tab open)
    "$TASK_CLI" tab focus "$tab"
    # ⌃U: 先に打たれていた文字を消す。残すと、コマンドの前に混ざって動かない。
    # && exit: エディターを終えたら、タブも閉じる。exec だと、履歴からもう一度動かされたときに、そのシェルごと終わる
    "$TASK_CLI" tab send "$tab" "$(printf '\025') $("$TASK_CLI" quote "$here/tab.sh" "$file") && exit" --enter
    exit
    ;;
esac

app=$(osascript -l JavaScript "$here/apps.js" "$PLUGIN_APP")
# open は、環境変数をアプリに渡す。今いるタスクなどが、エディターの中のターミナルに入らないように、空にする
clean() { exec env -i "$@"; }
case $PLUGIN_APP in
  # https://www.jetbrains.com/help/idea/opening-files-from-command-line.html
  com.jetbrains.* | com.google.android.studio) clean /usr/bin/open -n -a "$app" --args ${2:+--line "$2"} ${3:+--column "$3"} "$1" ;;
  # man xed と man xcode-select。桁は決められない
  com.apple.dt.Xcode) clean DEVELOPER_DIR="$app" /usr/bin/xed ${2:+--line "$2"} "$1" ;;
esac

# ほかは、a.rs:12:5 の形で渡す。名前に : があると、行の区切りと見分けられないので、行を付けない
goto=--goto at=$1${2:+:$2}${3:+:$3}
case $1 in *:*) goto='' at=$1 ;; esac
[ ! -d "$1" ] || goto=''
case $PLUGIN_APP in
  # https://www.sublimetext.com/docs/command_line.html
  com.sublimetext.4) clean "$app/Contents/SharedSupport/bin/subl" "$at" ;;
  # 書き方は zed コマンド（https://zed.dev/docs/reference/cli）と同じで、URL で渡す（Zed の open_listener.rs）。コマンドだと、下の code と同じことが起きる
  dev.zed.Zed) clean /usr/bin/open -a "$app" "zed://file$(printf %s "$at" | perl -pe 's{([^\w/:.~-])}{sprintf "%%%02X", ord $1}ge')" ;;
esac
# VS Code と、それを元にしたもの（https://code.visualstudio.com/docs/configure/command-line）。code コマンドの中身（VS Code の cli.ts）と
# 同じ起動を、直に行う。コマンドを通すと、まだ動いていないとき、利用者の PATH を知らないまま動き続け、拡張機能が道具を見つけられない。
# Cursor は、--classic が無いと、エディターではなく、エージェントの窓に出ることがある
[ "$PLUGIN_APP" != com.todesktop.230313mzl4w4u92 ] || goto="--classic $goto"
# これだけは、文字としてではなく、作業場所として開き、中に書かれたものが動くことがある
case $1 in *.code-workspace) exit 1 ;; esac
# shellcheck disable=SC2086
clean /usr/bin/open -n -g -a "$app" --args $goto "$at"
