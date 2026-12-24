# アカウント（設定ディレクトリ）を扱う。ほかのスクリプトが、初めに読み込む
home() {
  case $1 in
    "~" | "~/"*) printf %s "$HOME${1#?}" ;;
    *) printf %s "$1" ;;
  esac
}

# 登録したアカウントを、1 行に 1 つ「フォルダ<タブ>名前」で出す。設定には「仕事=~/.codex-work, 個人=~/.codex-home」のように書いてある。
# 相対パスのものは出さない（動かしたフォルダごとに、別の設定ディレクトリになる）
accounts() {
  printf '%s\n' "$PLUGIN_ACCOUNTS" | tr , '\n' | sed -n "s/^ *\([^=]*[^= ]\) *= *\(~\{0,1\}\/.*[^ ]\) *\$/\2$(printf '\t')\1/p"
}

# 設定ディレクトリ（引数）の、人に見せる名前。登録していなければ、フォルダの名前。指定していなければ、空
name_of() {
  [ -n "$1" ] || return 0
  found=$(accounts | while IFS=$(printf '\t') read -r folder name; do [ "$(home "$folder")" != "$1" ] || printf '%s\n' "$name"; done | head -n 1)
  printf %s "${found:-$(basename "$1")}"
}

# タブ（引数）の会話を思い出し、$session・$FOLDER と、動かした codex の番号 $pid に入れる。アカウントも、その会話のものにする
recall() {
  { IFS= read -r session && IFS= read -r FOLDER && IFS= read -r dir && IFS= read -r pid && PLUGIN_CONFIG_DIR=$dir; } 2> /dev/null < "$TASK_PLUGIN_DATA/tabs/$1"
}

# タブ（引数）で今動いている会話を思い出す。中断した後に、利用者が自分で起動した codex は hook を持たないので、覚えているのは前の会話
recall_live() {
  (recall "$1" && ps -ww -o command= -p "$pid" | grep -q hooks.SessionStart) && recall "$1"
}

# 動かすコマンドの、タブに出る名前
program=$(basename "${PLUGIN_COMMAND:-codex}")

# タブ（引数）で動いているコマンド。無ければ空。"" を付けないと、数として比べられて、3.1 と 3.10 が同じになる
running() { "$TASK_CLI" tab list | awk -F '\t' -v tab="$1" '$1 "" == tab "" { print $3 }'; }

# タブ（引数）で動かした codex のアカウントの名前（2 つ目の引数は、設定ディレクトリ）を、タブの名前の後ろに出す。
# 動き始めるまでは付けられないので、裏で待つ
show_account() {
  name=$(name_of "$2")
  [ -n "$name" ] || return 0
  {
    for _ in $(seq 50); do
      [ "$(running "$1")" != "$program" ] || {
        "$TASK_CLI" tab label "$1" "$name"
        break
      }
      sleep 0.2
    done
  } > /dev/null 2>&1 &
}

# 動いている会話の中から頼まれたら、その会話と同じアカウントにする（黙って、別のアカウントに任せない）。
# 別のプロジェクトのタスクで動かすなら、そのプロジェクトのもの
inherit() {
  [ -n "${TASK_TAB-}" ] && [ "$(running "$TASK_TAB")" = "$program" ] || return 0
  tasks=$("$TASK_CLI" task list)
  project() { printf '%s\n' "$tasks" | awk -F '\t' -v task="$1" '$1 == task { print $2 }'; }
  [ "$(project "${TASK_TAB%.*}")" != "$(project "$TASK_ID")" ] || recall_live "$TASK_TAB" || :
}

# 引数が「--account <名前>」で始まっていれば、そのアカウントにして（$chosen）、引数から除く。名前が空なら、アカウントを指定しない。
# 見つからなければ、ほかのアカウントで動かさずに断る
chosen=
if [ "${1-}" = --account ] && [ $# != 1 ]; then
  chosen=1
  PLUGIN_CONFIG_DIR=$(accounts | while IFS=$(printf '\t') read -r folder name; do [ "$name" != "$2" ] || printf '%s\n' "$folder"; done | head -n 1)
  [ -z "$2" ] || [ -n "$PLUGIN_CONFIG_DIR" ] || {
    case $TASK_LANGUAGE in
      ja) echo "アカウントが見つかりません: $2" ;;
      *) echo "Account not found: $2" ;;
    esac >&2
    exit 1
  }
  shift 2
fi
