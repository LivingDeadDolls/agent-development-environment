#!/bin/sh
# このフォルダの過去の会話から選んで再開する。引数にセッション ID か名前があれば、選ばずに開く
set -eu
exec "$(dirname "$0")/open.sh" --resume "$@"
