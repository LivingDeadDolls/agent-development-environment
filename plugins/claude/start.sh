#!/bin/sh
# 新しいタブで claude を起動し、タブの番号を出す。引数があれば、最初の指示として渡す
set -eu
exec "$(dirname "$0")/open.sh" "$@"
