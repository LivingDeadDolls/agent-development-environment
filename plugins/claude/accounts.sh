# アカウント（設定ディレクトリ）を扱う。ほかのスクリプトが、初めに読み込む
# 一覧の中で 1 件ずつサブシェルを作らずに済むよう、expand_home は変数に入れる
expand_home() {
  case $1 in
    "~" | "~/"*) expanded=$HOME${1#?} ;;
    *) expanded=$1 ;;
  esac
}
home() { expand_home "$1"; printf %s "$expanded"; }

# アカウントを、1 行に 1 つ「フォルダ<タブ>名前」で出す。普段のログインは、フォルダが空。名前は、付けていなければ空。
# 設定には「仕事=~/.claude-work, ~/.claude-home, 自宅=」のように、並べる順に書いてある。最後のものは普段のログインで、名前が無ければ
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
  active=$(home "$PLUGIN_CONFIG_DIR")
  accounts | {
    while IFS= read -r line; do
      expand_home "${line%%	*}"
      [ "$expanded" != "$active" ] || exit 0
    done
    exit 1
  } || PLUGIN_ACCOUNTS="${PLUGIN_ACCOUNTS:+$PLUGIN_ACCOUNTS, }$PLUGIN_CONFIG_DIR"
}

# 調べた結果を保存しておくファイル。引数は、調べるもの（ask_ の後ろの名前）と、設定ディレクトリ
saved_at() { printf '%s/%s-%s' "$TASK_PLUGIN_DATA" "$1" "$(printf %s "$2" | cksum | cut -d ' ' -f 1)"; }

# 調べた結果を、保存しておいて出す。引数は、調べるもの・設定ディレクトリ・何分前までを新しいとみなすか・待つか。4 つ目は、
# now なら、調べ終わるまで待つ。無ければ、古いものを出しつつ、次のために裏で調べ直す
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
      now) renew "$1" "$2" ;;
      *) if [ -e "$saved" ]; then renew "$1" "$2" > /dev/null 2>&1 & else renew "$1" "$2"; fi ;;
    esac
  fi
  cat "$saved"
)

# ログインと使用量を調べ直すまでの分数。一覧では、古くなったものだけを一度に調べる
who_minutes=2
used_minutes=4

# 「メールアドレス<タブ>組織名<タブ>プラン」。ログインしていなければ「<タブ><タブ><タブ>out」、分からなければ空
who() { cached who "$1" "$who_minutes" "${2-}"; }

# 古いときだけ聞き直す。ログインしていなければ、使用量は聞かない
refresh_account() {
  [ "$(who "$1" now | cut -f 4)" = out ] || [ "$PLUGIN_USAGE" = false ] || cached used "$1" "$used_minutes" now > /dev/null
}

# 設定の子ページ（page）と、メニューの選択肢（choices）
account_rows() {
  adopt
  lines=$(accounts)
  # PERL_UNICODE が設定されていても、cksum と同じくパスをバイト列のまま扱う
  printf '%s\n' "$lines" | perl -C0 "$here/rows.pl" stale "$who_minutes" "$used_minutes" | {
    while IFS= read -r folder; do
      expand_home "$folder"
      refresh_account "$expanded" &
    done
    wait
  }
  # 聞けなければ、ログインは古くても、使用量は 1 時間前までのものを出す
  case $TASK_LANGUAGE in
    ja) usual="普段のログイン"; out="ログインしていません"; spent="使用済み" ;;
    *) usual="Usual sign-in"; out="Not signed in"; spent="used" ;;
  esac
  printf '%s\n' "$lines" | perl -C0 "$here/rows.pl" "$1" 100000 60 "$usual" "$out" "$spent" "$(home "$PLUGIN_CONFIG_DIR")"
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
    accounts | EMAIL=$1 perl -C0 "$(dirname "$0")/rows.pl" folder "$who_minutes" | {
      # 一致済みならフォルダだけ。タブのある行は、従来どおり順に調べ、見つかった所で止める
      while IFS= read -r line; do
        folder=${line%%	*}
        if [ "$folder" = "$line" ] || [ "$(who "$(home "$folder")" | cut -f 1)" = "$1" ]; then
          printf '%s\n' "$folder"
          exit
        fi
      done
      exit 1
    }
}

# 誰でログインしているかを、claude に聞く。引数は、設定ディレクトリ。会話はしない
ask_who() {
  here=$(cd "$(dirname "$0")" && pwd)
  PLUGIN_CONFIG_DIR=$1
  # 無いフォルダを渡すと、claude が作ってしまう。まだ開いていないアカウントは、ログインもしていない
  [ -z "$1" ] || [ -d "$1" ] || {
    printf '\t\t\tout\n'
    return
  }
  . "$here/claude.sh"
  cd /
  # プランの正しい名前は、人が読む形のほうにだけある（JSON の subscriptionType は、Ultra でも max）
  for form in --text --json; do perl -e 'alarm 10; exec @ARGV' "$claude" auth status $form || :; done | osascript -l JavaScript "$here/who.js"
}

# 使用量を、claude に聞く。引数は、設定ディレクトリ。会話はせず、記録も残さない
ask_used() {
  here=$(cd "$(dirname "$0")" && pwd)
  PLUGIN_CONFIG_DIR=$1
  . "$here/claude.sh"
  # 付けたままだと、使用量も取りに行かない
  unset CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC
  cd /
  # skip_behaviors が無いと、過去の会話を全部調べて、30 秒ほどかかる
  echo '{"type":"control_request","request_id":"used","request":{"subtype":"get_usage","skip_behaviors":true}}' |
    perl "$here/ask.pl" '"control_response"' "$claude" -p --setting-sources user --settings '{"disableAllHooks":true}' \
      --strict-mcp-config --no-session-persistence --input-format stream-json --output-format stream-json --verbose |
    osascript -l JavaScript "$here/used.js"
}

# ブラウザーでログインし、終わるまで待つ。引数は、設定ディレクトリ。裏（&）で動かして使う（止められるように、claude に入れ替わる）
login() {
  PLUGIN_CONFIG_DIR=$1
  . "$(dirname "$0")/claude.sh"
  unset CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC
  cd /
  command -v "$claude" > /dev/null || exit 127
  exec "$claude" auth login
}

# タブ（引数）の会話を思い出し、$session と $FOLDER に入れる。アカウントも、その会話のものにする。
# 前の版で覚えたものには、アカウントが無い。そのときは、設定のもの
recall() {
  { IFS= read -r session && IFS= read -r FOLDER && { ! IFS= read -r dir || PLUGIN_CONFIG_DIR=$dir; }; } 2> /dev/null < "$TASK_PLUGIN_DATA/tabs/$1"
}

# 動かすコマンドの、タブに出る名前
program=$(basename "${PLUGIN_COMMAND:-claude}")

# タブ（引数）で動いているコマンド。無ければ空。"" を付けないと、数として比べられて、3.1 と 3.10 が同じになる
running() { "$TASK_CLI" tab list | awk -F '\t' -v tab="$1" '$1 "" == tab "" { print $3 }'; }

# タブ（引数）で動かした claude のアカウントの名前（2 つ目の引数は、設定ディレクトリ）を、タブの名前の後ろに出す。
# 動き始めるまでは付けられないので、裏で待つ
show_account() {
  {
    name=$(name_of "$2")
    [ -n "$name" ] || exit 0
    for _ in $(seq 50); do
      [ "$(running "$1")" != "$program" ] || {
        "$TASK_CLI" tab label "$1" -- "$name"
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
  [ "$(project "${TASK_TAB%.*}")" != "$(project "$TASK_ID")" ] || recall "$TASK_TAB" || :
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
