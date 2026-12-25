#!/bin/sh
# 今いるフォルダ（画面からなら、タスクのフォルダ）を、エディターで開く。引数は、選んだエディター。無ければ、設定のもの
set -eu
PLUGIN_APP=${1-$PLUGIN_APP}
folder=$(pwd)
# 指定なしなら Finder。既定のアプリに任せると、アプリの形をしたフォルダが、動いてしまう
[ -n "$PLUGIN_APP" ] || exec env -i /usr/bin/open -a Finder "$folder"
export PLUGIN_APP
exec "$(dirname "$0")/open.sh" "$folder"
