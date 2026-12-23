#!/bin/sh
# このフォルダの、最後の会話の続きから始める
set -eu
exec "$(dirname "$0")/open.sh" --continue "$@"
