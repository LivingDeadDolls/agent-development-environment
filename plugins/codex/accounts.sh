# アカウント（設定ディレクトリ）を扱う。ほかのスクリプトが、初めに読み込む
home() {
  case $1 in
    "~" | "~/"*) printf %s "$HOME${1#?}" ;;
    *) printf %s "$1" ;;
  esac
}

# アカウントを、1 行に 1 つ「フォルダ<タブ>名前」で出す。普段のログインは、フォルダが空。名前は、付けていなければ空。
# 設定には「仕事=~/.codex-work, ~/.codex-home, 自宅=」のように、並べる順に書いてある。最後のものは普段のログインで、名前が無ければ
# 「=」だけ。書いてなければ、普段のログインを先頭にする。
# 相対パスのものは出さない（動かしたフォルダごとに、別の設定ディレクトリになる）
accounts() { listed; }
# 設定に書いてあるが、フォルダとして読めない項目を、1 行に 1 つ、書いてあるまま出す（書き戻すときに消さないため）
unread() { listed unread; }
listed() {
  printf '%s\n' "$PLUGIN_ACCOUNTS" | tr , '\n' | awk -v unread="${1-}" '
    function trim(text) { gsub(/^ +| +$/, "", text); return text }
    { name = ""; written = folder = trim($0) }
    written == "" { next }
    folder !~ /^~?\// && (at = index(folder, "=")) {
      name = trim(substr(folder, 1, at - 1))
      folder = trim(substr(folder, at + 1))
      if (folder == "") {
        if (!usual++) all = all "\t" name "\n"
        next
      }
    }
    folder ~ /^~?\/./ {
      if (!seen[folder]++) all = all folder "\t" name "\n"
      next
    }
    { rest = rest written "\n" }
    END { printf "%s", (unread ? rest : (usual ? "" : "\t\n") all) }'
}

# 使っている設定ディレクトリが一覧に無ければ（前の版の「設定ディレクトリ」に書いたものなど）、最後に足す
adopt() {
  case $PLUGIN_CONFIG_DIR in *,*) return 0 ;; "~/"* | /*) ;; *) return 0 ;; esac
  accounts | cut -f 1 | {
    while IFS= read -r folder; do [ "$(home "$folder")" != "$(home "$PLUGIN_CONFIG_DIR")" ] || exit 0; done
    exit 1
  } || PLUGIN_ACCOUNTS="${PLUGIN_ACCOUNTS:+$PLUGIN_ACCOUNTS, }$PLUGIN_CONFIG_DIR"
}

# 調べた結果を保存しておくファイル。引数は、調べるもの（ask_ の後ろの名前）と、設定ディレクトリ
saved_at() { printf '%s/%s-%s' "$TASK_PLUGIN_DATA" "$1" "$(printf %s "$2" | cksum | cut -d ' ' -f 1)"; }

# 調べた結果を、保存しておいて出す。引数は、調べるもの・設定ディレクトリ・何分前までを新しいとみなすか・待つか。4 つ目は、
# now なら、調べ終わるまで待つ。saved なら、調べずに、新しいものがあれば出す。無ければ、古いものを出しつつ、次のために裏で調べ直す
cached() (
  saved=$(saved_at "$1" "$2")
  renew() {
    new=$(mktemp "$saved.XXXXXX")
    if ("ask_$1" "$2") > "$new" 2> /dev/null; then
      mv "$new" "$saved"
    else
      # 聞けないだけなら、前の結果を残す
      rm -f "$new"
      [ -e "$saved" ] || : > "$saved"
    fi
  }
  if [ -z "$(find "$saved" -mmin "-$3" 2> /dev/null)" ]; then
    case ${4-} in
      saved) exit 0 ;;
      now) renew "$1" "$2" ;;
      *) if [ -e "$saved" ]; then renew "$1" "$2" > /dev/null 2>&1 & else renew "$1" "$2"; fi ;;
    esac
  fi
  cat "$saved"
)

# 設定ディレクトリ（引数。空なら、普段のログイン）でログインしている人を「メールアドレス<タブ>組織名<タブ>プラン」で出す。
# ログインしていなければ「<タブ><タブ><タブ>out」、分からなければ空。2 つ目の引数は、cached の 4 つ目（saved なら、古くてもよい）
who() {
  case ${2-} in
    saved) cached who "$1" 100000 saved ;;
    *) cached who "$1" 2 "${2-}" ;;
  esac
}

# 設定ディレクトリ（引数）の使用量を、枠ごとに「長さ（分）:使った割合:色:名前」で、タブで区切って出す。取れない枠は出さない。
# 色は warning か error。名前は、特定のモデルだけの枠のもの（ほかの枠は空）。2 つ目の引数は、cached の 4 つ目（saved なら、1 時間前まで）。
# 設定でオフにしていれば、聞かない
used() {
  [ "$PLUGIN_USAGE" = false ] || case $2 in
    saved) cached used "$1" 60 saved ;;
    *) cached used "$1" 4 "$2" ;;
  esac
}

# 使用量（used の出力を標準入力に）を、棒の形「見出し=割合=文=色」にして、タブで区切る
meters() {
  case $TASK_LANGUAGE in
    ja) spent="使用済み" ;;
    *) spent="used" ;;
  esac
  awk -F '\t' -v spent="$spent" '{
    for (i = 1; i <= NF; i++) {
      split($i, one, ":")
      span = one[4] != "" ? one[4] : one[1] % 1440 == 0 ? one[1] / 1440 "d" : one[1] / 60 "h"
      printf "%s%s=%s=%s%% %s=%s", (i > 1 ? "\t" : ""), span, one[2], one[2], spent, one[3]
    }
  }'
}

# 使用量のうち、特定のモデルだけのものを除いて、いちばん上限に近い枠
fullest() { tr '\t' '\n' | awk -F : '$2 != "" && $4 == "" && (best == "" || $2 + 0 > most) { best = $0; most = $2 + 0 } END { print best }'; }

# どのアカウントも、一度に調べ始めて、終わるまで待つ。ログインしていなければ、使用量は聞かない
look_up() {
  accounts | cut -f 1 | {
    while IFS= read -r folder; do
      dir=$(home "$folder")
      { [ "$(who "$dir" now | cut -f 4)" = out ] || used "$dir" now > /dev/null; } &
    done
    wait
  }
}

# 設定ディレクトリ（引数）の、タブに出す短い名前。付けていなければ、メールアドレスの @ より前。それも分からなければ、フォルダの名前。
# 普段のログインは、名前を付けたときだけ
name_of() {
  found=$(accounts | while IFS= read -r line; do [ "$(home "${line%%	*}")" != "$1" ] || printf '%s\n' "${line#*	}"; done | head -n 1)
  if [ -z "$found" ] && [ -n "$1" ]; then
    found=$(who "$1" | cut -f 1)
    found=${found%%@*}
    [ -n "$found" ] || found=$(basename "$1")
  fi
  printf %s "$found"
}

# 名前か、メールアドレス（引数）の、設定ディレクトリ。見つからなければ失敗する
folder_of() {
  accounts | NAME=$1 awk -F '\t' '$2 "" == ENVIRON["NAME"] "" { print $1; found = 1; exit } END { exit !found }' ||
    accounts | cut -f 1 | {
      while IFS= read -r folder; do
        [ "$(who "$(home "$folder")" | cut -f 1)" != "$1" ] || {
          printf '%s\n' "$folder"
          exit
        }
      done
      exit 1
    }
}

# アカウント（accounts の 1 行）を「フォルダ<タブ>見出し<タブ>短い文字」にする。見出しはメールアドレスで、名前は短い文字にする。
# メールアドレスが分からなければ、名前を見出しにする。look_up の後に使う
shown() {
  folder=${1%%	*}
  name=${1#*	}
  title=$(who "$(home "$folder")" saved | cut -f 1)
  if [ -z "$title" ]; then
    title=$name
    name=
  fi
  if [ -z "$title" ]; then
    case $TASK_LANGUAGE in
      ja) title="普段のログイン" ;;
      *) title="Usual sign-in" ;;
    esac
    [ -z "$folder" ] || title=$(basename "$folder")
  fi
  printf '%s\t%s\t%s\n' "$folder" "$title" "$name"
}

# 誰でログインしているかを、codex に聞く。引数は、設定ディレクトリ。会話はしない
ask_who() {
  here=$(cd "$(dirname "$0")" && pwd)
  PLUGIN_CONFIG_DIR=$1
  # 無いフォルダを渡すと、codex は動かない。まだ開いていないアカウントは、ログインもしていない
  [ -z "$1" ] || [ -d "$1" ] || {
    printf '\t\t\tout\n'
    return
  }
  . "$here/codex.sh"
  cd /
  printf '%s\n' '{"id":1,"method":"initialize","params":{"clientInfo":{"name":"accounts","title":null,"version":"1.0.0"},"capabilities":null}}' \
    '{"method":"initialized"}' '{"id":2,"method":"account/read","params":{"refreshToken":false}}' |
    perl "$here/ask.pl" '"id":2\b' "$codex" app-server | osascript -l JavaScript "$here/who.js"
}

# 使用量を、codex に聞く。引数は、設定ディレクトリ。会話はしない
ask_used() {
  here=$(cd "$(dirname "$0")" && pwd)
  PLUGIN_CONFIG_DIR=$1
  . "$here/codex.sh"
  cd /
  printf '%s\n' '{"id":1,"method":"initialize","params":{"clientInfo":{"name":"accounts","title":null,"version":"1.0.0"},"capabilities":null}}' \
    '{"method":"initialized"}' '{"id":2,"method":"account/rateLimits/read"}' |
    perl "$here/ask.pl" '"id":2\b' "$codex" app-server | osascript -l JavaScript "$here/used.js"
}

# ブラウザーでログインし、終わるまで待つ。引数は、設定ディレクトリ。裏（&）で動かして使う（止められるように、codex に入れ替わる）
login() {
  PLUGIN_CONFIG_DIR=$1
  . "$(dirname "$0")/codex.sh"
  cd /
  command -v "$codex" > /dev/null || exit 127
  exec "$codex" login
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
  {
    name=$(name_of "$2")
    [ -n "$name" ] || exit 0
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

# 引数が「--account <名前かメールアドレス>」で始まっていれば、そのアカウントにして（$chosen）、引数から除く。空なら、普段のログイン。
# 見つからなければ、ほかのアカウントで動かさずに断る
chosen=
if [ "${1-}" = --account ] && [ $# != 1 ]; then
  chosen=1
  PLUGIN_CONFIG_DIR=
  [ -z "$2" ] || PLUGIN_CONFIG_DIR=$(folder_of "$2") || {
    case $TASK_LANGUAGE in
      ja) echo "アカウントが見つかりません: $2" ;;
      *) echo "Account not found: $2" ;;
    esac >&2
    exit 1
  }
  shift 2
fi
