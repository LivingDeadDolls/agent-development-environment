#!/bin/sh
# 設定の子ページ「アカウント」。引数が無ければ、1 アカウント 1 行で出す。あれば、その操作をする:
# add（ログインして追加）・cancel（追加を待つのをやめる）・use（切り替え）・rename（名前を変更）・remove（登録を外す）・move（並べ替え）。
# 2 つ目の引数は、行の値（設定ディレクトリ。空なら、普段のログイン）、3 つ目は、打った名前か、動かした後の順番
set -eu
. "$(dirname "$0")/accounts.sh"

set_to() { "$TASK_CLI" config set "plugins.claude.$1" -- "$2" > /dev/null; }
# 待っている間などに変わっていることがあるので、変える直前に読み直す
reload() { PLUGIN_ACCOUNTS=$("$TASK_CLI" config list | awk -F '\t' '$1 == "plugins.claude.accounts" { print $2 }'); }
# 標準入力の「フォルダ<タブ>名前」を、設定に書く形にして保存する
save() {
  set_to accounts "$(awk -F '\t' '
    # 名前の無い普段のログインは、先頭なら書かなくてよい
    { item = $2 != "" || ($1 == "" && NR > 1) ? $2 "=" $1 : $1 }
    item != "" { printf "%s%s", (some ? ", " : ""), item; some = 1 }')"
}

# 追加を待っている間に、やめると伝えるためのファイル
stop=$TASK_PLUGIN_DATA/stop-login

case ${1-} in
  "")
    look_up
    now=$(home "$PLUGIN_CONFIG_DIR")
    case $TASK_LANGUAGE in
      ja) out="ログインしていません" ;;
      *) out="Not signed in" ;;
    esac
    accounts | while IFS= read -r line; do
      dir=$(home "${line%%	*}")
      actions="use rename remove"
      current=
      [ "$dir" != "$now" ] || {
        current=current
        actions="rename remove"
      }
      [ -n "$dir" ] || actions=${actions% remove}
      who=$(who "$dir")
      used=
      [ "$(printf %s "$who" | cut -f 4)" = out ] || used=$(used "$dir" | meters)
      shown "$line" | WHO=$who USED=$used OUT=$out CURRENT=$current ACTIONS=$actions awk -F '\t' '{
        split(ENVIRON["WHO"], who, "\t")
        detail = who[2] (who[2] != "" && who[3] != "" ? " · " : "") who[3]
        if (who[4] == "out") detail = ENVIRON["OUT"]
        print $0 "\t" detail "\t" ENVIRON["CURRENT"] "\t" ENVIRON["ACTIONS"] "\t" ENVIRON["USED"]
      }'
    done
    ;;
  add)
    rm -f "$stop"
    mkdir -p "$TASK_PLUGIN_DATA/accounts"
    dir=$(mktemp -d "$TASK_PLUGIN_DATA/accounts/XXXXXX")
    login "$dir" < /dev/null > /dev/null 2>&1 &
    pid=$!
    # 10 分まで待つ
    left=2400
    while kill -0 "$pid" 2> /dev/null && [ ! -e "$stop" ] && [ "$left" != 0 ]; do
      sleep 0.25
      left=$((left - 1))
    done
    kill "$pid" 2> /dev/null || :
    code=0
    wait "$pid" 2> /dev/null || code=$?
    if [ "$code" = 0 ]; then
      reload
      case $dir in "$HOME"/*) dir="~${dir#"$HOME"}" ;; esac
      { accounts && printf '%s\t\n' "$dir"; } | save
      exit
    fi
    # 今作ったばかりの、ログインしていないフォルダ
    rm -rf "$dir"
    [ ! -e "$stop" ] || {
      rm -f "$stop"
      exit
    }
    case $TASK_LANGUAGE in
      ja) echo "ログインできませんでした。もう一度お試しください" ;;
      *) echo "Couldn't sign in. Try again" ;;
    esac >&2
    exit 1
    ;;
  cancel) : > "$stop" ;;
  use) set_to config_dir "$2" ;;
  rename)
    # 設定に書く形（accounts）で、区切りやフォルダとして読まれるもの
    case $3 in *[,=]* | "~"* | /*)
      case $TASK_LANGUAGE in
        ja) echo "名前に「,」「=」は使えません。先頭に「~」「/」も使えません" ;;
        *) echo "Names can't contain \",\" or \"=\", or start with \"~\" or \"/\"" ;;
      esac >&2
      exit 1
      ;;
    esac
    reload
    accounts | FOLDER=$2 NAME=$3 awk -F '\t' '{ print $1 "\t" ($1 "" == ENVIRON["FOLDER"] "" ? ENVIRON["NAME"] : $2) }' | save
    ;;
  remove)
    [ -n "$2" ] || exit 1
    # フォルダとログインは残す。使っていたものなら、普段のログインに戻す
    [ "$(home "$PLUGIN_CONFIG_DIR")" != "$(home "$2")" ] || set_to config_dir ""
    reload
    accounts | FOLDER=$2 awk -F '\t' '$1 "" != ENVIRON["FOLDER"] ""' | save
    ;;
  move)
    case $3 in "" | 0* | *[!0-9]*) exit 1 ;; esac
    reload
    accounts | FOLDER=$2 PLACE=$3 awk -F '\t' '
      $1 "" == ENVIRON["FOLDER"] "" { moved = $0; found = 1; next }
      { rest[++count] = $0 }
      END {
        for (i = 1; i <= count; i++) {
          if (found && i == ENVIRON["PLACE"] + 0) { print moved; found = 0 }
          print rest[i]
        }
        if (found) print moved
      }' | save
    ;;
esac
