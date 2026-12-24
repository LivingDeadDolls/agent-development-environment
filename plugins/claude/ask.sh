#!/bin/sh
# タブの中で、どのアカウントで起動するかを選んでもらう（pick.sh が打ち込む）。引数は、このプロジェクトのもの（設定の config_dir）と、
# 登録したもの（設定の accounts）と、画面の言語
set -eu
now=$1
PLUGIN_ACCOUNTS=$2
TASK_LANGUAGE=$3
. "$(dirname "$0")/accounts.sh"

say() { case $TASK_LANGUAGE in ja) printf "$1" ;; *) printf "$2" ;; esac; }
# 設定に、登録していないフォルダが書いてあれば、それも並べる
list=$({ say '\t指定なし\n' '\tNot set\n'; accounts; printf '%s\t\n' "$now"; } | awk -F '\t' '!seen[$1]++')
clear || :
say 'Claude Code のアカウント\n\n' 'Claude Code accounts\n\n'
printf '%s\n' "$list" | now=$now mark=$(say '（このプロジェクト）' '(this project)') awk -F '\t' '{ print "  " NR ($2 == "" ? "" : "  " $2) ($1 == "" ? "" : "  " $1) ($1 == ENVIRON["now"] ? "  " ENVIRON["mark"] : "") }'
[ -n "$(accounts)" ] || say '\n設定の「プラグイン」→「Claude Code」の「アカウントの登録」に書くと、ここに並びます。\n' '\nAdd accounts under Plugins > Claude Code > Registered accounts in the settings to list them here.\n'
echo
while :; do
  say '番号（Enter だけなら、このプロジェクトのもの）: ' 'Number (Enter for the one of this project): '
  IFS= read -r number || exit 0
  [ -n "$number" ] || { folder=$now && break; }
  # 番号は、文字として比べる
  line=$(printf '%s\n' "$list" | number=$number awk 'NR "" == ENVIRON["number"] ""')
  [ -z "$line" ] || { folder=${line%%"$(printf '\t')"*} && break; }
done
# ここが終わってシェルに戻った後に、このタブに打ち込んでもらう
("$TASK_CLI" claude pick "$folder" > /dev/null &)
