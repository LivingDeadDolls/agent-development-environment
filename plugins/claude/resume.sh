#!/bin/sh
# このフォルダの過去の会話から選んで再開する。引数にセッション ID か名前があれば、選ばずに開く。--account は start.sh と同じ
set -eu
here=$(dirname "$0")
asked=${1-}
. "$here/accounts.sh"
# 会話の記録は、アカウントごとに分かれている。アカウントの指定が無ければ、その ID の会話があるアカウントで開く
if [ $# != 0 ] && [ "$asked" != --account ]; then
  found=$({ printf '%s\n' "$PLUGIN_CONFIG_DIR" ''; accounts | cut -f 1; } | while IFS= read -r dir; do
    ls "$(home "${dir:-~/.claude}")/projects/"*"/$1.jsonl" > /dev/null 2>&1 || continue
    # 点は、見つかったしるし（アカウントを指定しないものは、空なので）
    printf '%s.\n' "$dir"
    break
  done)
  [ -z "$found" ] || PLUGIN_CONFIG_DIR=${found%.}
fi
exec "$here/open.sh" --resume "$@"
