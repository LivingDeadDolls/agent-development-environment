#!/bin/sh
# 設定の子ページ「アカウント」。引数が無ければ、1 アカウント 1 行で出す。あれば、その操作をする:
# add（ログインして追加）・cancel（追加を待つのをやめる）・use（切り替え）・rename（名前を変更）・remove（登録を外す）・move（並べ替え）。
# 2 つ目の引数は、行の値（設定ディレクトリ。空なら、普段のログイン）、3 つ目は、打った名前か、動かした後の順番。
# register は、ログインの済んだフォルダを一覧に足す（add の中からだけ呼ぶ）
set -eu
# 読んで書き戻すものは、1 つずつ動かす（続けて頼まれたとき、前の変更を消さない）
case ${1-}:${LOCKED-} in
  use: | rename: | remove: | move: | register:) exec env LOCKED=1 lockf -k "$TASK_PLUGIN_DATA/accounts.lock" "$0" "$@" ;;
esac
. "$(dirname "$0")/accounts.sh"

set_to() { "$TASK_CLI" config set "plugins.claude.$1" -- "$2" > /dev/null; }
# 待っている間などに変わっていることがあるので、変える直前に読み直す
reload() {
  settings=$("$TASK_CLI" config list)
  setting() { printf '%s\n' "$settings" | awk -F '\t' -v key="plugins.claude.$1" '$1 == key { print $2 }'; }
  PLUGIN_ACCOUNTS=$(setting accounts)
  PLUGIN_CONFIG_DIR=$(setting config_dir)
  adopt
}
# 標準入力の「フォルダ<タブ>名前」を、設定に書く形にして保存する。読めなかった項目も、消さずに後ろに残す
save() {
  set_to accounts "$({
    awk -F '\t' '
      # 名前の無い普段のログインは、先頭なら書かなくてよい
      { item = $2 != "" || ($1 == "" && NR > 1) ? $2 "=" $1 : $1 }
      item != "" { print item }'
    unread
  } | awk '{ printf "%s%s", (NR > 1 ? ", " : ""), $0 }')"
}

# 追加を待っている間に、やめると伝えるためのファイル
stop=$TASK_PLUGIN_DATA/stop-login

case ${1-} in
  "")
    adopt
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
      who=$(who "$dir" saved)
      used=
      [ "$(printf %s "$who" | cut -f 4)" = out ] || used=$(used "$dir" saved | meters)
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
      # 一覧に足せなければ（アプリを終えたなど）、どこからも見えないログインを残さない
      "$0" register "$dir" || {
        rm -rf "$dir"
        exit 1
      }
      exit
    fi
    # 今作ったばかりの、ログインしていないフォルダ
    rm -rf "$dir"
    [ ! -e "$stop" ] || {
      rm -f "$stop"
      exit
    }
    # login が、実行ファイルを見つけられなかった
    [ "$code" != 127 ] || {
      case $TASK_LANGUAGE in
        ja) echo "claude が見つかりません。インストールするか、「実行ファイルのパス」を設定してください" ;;
        *) echo "claude wasn't found. Install it, or set “Path to the executable”" ;;
      esac >&2
      exit 1
    }
    case $TASK_LANGUAGE in
      ja) echo "ログインできませんでした。もう一度お試しください" ;;
      *) echo "Couldn't sign in. Try again" ;;
    esac >&2
    exit 1
    ;;
  cancel) : > "$stop" ;;
  register)
    reload
    dir=$2
    case $dir in "$HOME"/*) dir="~${dir#"$HOME"}" ;; esac
    { accounts && printf '%s\t\n' "$dir"; } | save
    ;;
  use)
    listed=$PLUGIN_ACCOUNTS
    reload
    # 一覧に無かったものは、切り替えると分からなくなるので、先に残す
    [ "$PLUGIN_ACCOUNTS" = "$listed" ] || accounts | save
    set_to config_dir "$2"
    ;;
  rename)
    name=$(printf %s "$3" | tr '\t\n' '  ' | sed 's/^ *//; s/ *$//')
    # 設定に書く形（accounts）で、区切りやフォルダとして読まれるもの
    case $name in *[,=]* | "~"* | /*)
      case $TASK_LANGUAGE in
        ja) echo "名前に「,」「=」は使えません。先頭に「~」「/」も使えません" ;;
        *) echo "Names can't contain \",\" or \"=\", or start with \"~\" or \"/\"" ;;
      esac >&2
      exit 1
      ;;
    esac
    reload
    # 同じ名前が 2 つあると、名前で選んで起動するときに、どちらか分からない
    accounts | FOLDER=$2 NAME=$name awk -F '\t' '$2 != "" && $2 "" == ENVIRON["NAME"] "" && $1 "" != ENVIRON["FOLDER"] "" { exit 1 }' || {
      case $TASK_LANGUAGE in
        ja) echo "同じ名前のアカウントがあります: $name" ;;
        *) echo "Another account has the same name: $name" ;;
      esac >&2
      exit 1
    }
    accounts | FOLDER=$2 NAME=$name awk -F '\t' '{ print $1 "\t" ($1 "" == ENVIRON["FOLDER"] "" ? ENVIRON["NAME"] : $2) }' | save
    ;;
  remove)
    [ -n "$2" ] || exit 1
    reload
    accounts | FOLDER=$2 awk -F '\t' '$1 "" != ENVIRON["FOLDER"] ""' | save
    # フォルダとログインは残す。使っていたものなら、普段のログインに戻す
    dir=$(home "$2")
    [ "$(home "$PLUGIN_CONFIG_DIR")" != "$dir" ] || set_to config_dir ""
    rm -f "$(saved_at who "$dir")" "$(saved_at used "$dir")"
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
