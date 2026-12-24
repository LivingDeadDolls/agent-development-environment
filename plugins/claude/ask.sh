#!/bin/sh
# タブの中で、どのアカウントで起動するかを選んでもらう（pick.sh が打ち込む）。引数は、このプロジェクトのもの（設定の config_dir）と、
# 登録したもの（設定の accounts）
set -eu
now=$1
PLUGIN_ACCOUNTS=$2
. "$(dirname "$0")/accounts.sh"

# 設定に、登録していないフォルダが書いてあれば、それも並べる
list=$({ printf '\t指定なし\n'; accounts; printf '%s\t\n' "$now"; } | awk -F '\t' '!seen[$1]++')
clear || :
printf 'Claude Code のアカウント\n\n'
printf '%s\n' "$list" | now=$now awk -F '\t' '{ print "  " NR ($2 == "" ? "" : "  " $2) ($1 == "" ? "" : "  " $1) ($1 == ENVIRON["now"] ? "  （このプロジェクト）" : "") }'
[ -n "$(accounts)" ] || printf '\n設定の「プラグイン」→「Claude Code」の「アカウントの登録」に書くと、ここに並びます。\n'
echo
while :; do
  printf '番号（Enter だけなら、このプロジェクトのもの）: '
  IFS= read -r number || exit 0
  [ -n "$number" ] || { folder=$now && break; }
  # 番号は、文字として比べる
  line=$(printf '%s\n' "$list" | number=$number awk 'NR "" == ENVIRON["number"] ""')
  [ -z "$line" ] || { folder=${line%%"$(printf '\t')"*} && break; }
done
# ここが終わってシェルに戻った後に、このタブに打ち込んでもらう
("$TASK_CLI" claude pick "$folder" > /dev/null &)
