#!/bin/sh
# 設定の「作ったときの実行」で選べるもの
case $TASK_LANGUAGE in
  ja) printf '%s\t%s\n' auto '自動で実行' ask '確認してから実行' never '実行しない' ;;
  *) printf '%s\t%s\n' auto 'Automatic' ask 'Ask first' never 'Never' ;;
esac
