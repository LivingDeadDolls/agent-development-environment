# アカウント（設定ディレクトリ）を扱う。ほかのスクリプトが、初めに読み込む
home() {
  case $1 in
    "~" | "~/"*) printf %s "$HOME${1#?}" ;;
    *) printf %s "$1" ;;
  esac
}

# 登録したアカウントを、1 行に 1 つ「フォルダ<タブ>名前」で出す。設定には「仕事=~/.claude-work, 個人=~/.claude-home」のように書いてある。
# 相対パスのものは出さない（claude が、動かしたフォルダごとに別の設定ディレクトリを作る）
accounts() {
  printf '%s\n' "$PLUGIN_ACCOUNTS" | tr , '\n' | sed -n "s/^ *\([^=]*[^= ]\) *= *\([~/].*[^ ]\) *\$/\2$(printf '\t')\1/p"
}

# 設定ディレクトリ（引数）の、人に見せる名前。登録していなければ、フォルダの名前。指定していなければ、空
name_of() {
  [ -n "$1" ] || return 0
  found=$(accounts | while IFS=$(printf '\t') read -r folder name; do [ "$(home "$folder")" != "$1" ] || printf '%s\n' "$name"; done | head -n 1)
  printf %s "${found:-$(basename "$1")}"
}

# アカウントの名前を、タブの名前の後ろに出す。引数は、タブ・動かしたコマンドの名前・設定ディレクトリ。
# 動き始めるまでは付けられないので、裏で待つ
show_account() {
  name=$(name_of "$3")
  [ -n "$name" ] || return 0
  {
    for _ in $(seq 50); do
      [ "$("$TASK_CLI" tab list | awk -F '\t' -v tab="$1" '$1 "" == tab "" { print $3 }')" != "$2" ] || break
      sleep 0.2
    done
    "$TASK_CLI" tab label "$1" "$name"
  } > /dev/null 2>&1 &
}

# タブ（引数）の会話を思い出し、$session と $FOLDER に入れる。アカウントも、その会話のものにする。
# 前の版で覚えたものには、アカウントが無い。そのときは、設定のもの
recall() {
  { IFS= read -r session && IFS= read -r FOLDER && { ! IFS= read -r dir || PLUGIN_CONFIG_DIR=$dir; }; } 2> /dev/null < "$TASK_PLUGIN_DATA/tabs/$1"
}

# 引数が「--account <名前>」で始まっていれば、そのアカウントにして、引数から除く。名前が空なら、アカウントを指定しない。
# 見つからなければ、ほかのアカウントで動かさずに断る
if [ "${1-}" = --account ] && [ $# != 1 ]; then
  PLUGIN_CONFIG_DIR=$(accounts | while IFS=$(printf '\t') read -r folder name; do [ "$name" != "$2" ] || printf '%s\n' "$folder"; done | head -n 1)
  [ -z "$2" ] || [ -n "$PLUGIN_CONFIG_DIR" ] || {
    echo "アカウントが見つかりません: $2" >&2
    exit 1
  }
  shift 2
fi
