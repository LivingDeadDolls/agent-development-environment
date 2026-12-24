#!/bin/sh
# 選んだアカウントで claude を起動する。引数は、設定ディレクトリ（メニューで選んだもの。空なら、アカウントを指定しない）。
# 無ければ、プロジェクトのもの
set -eu
PLUGIN_CONFIG_DIR=${1-$PLUGIN_CONFIG_DIR}
exec "$(dirname "$0")/open.sh"
