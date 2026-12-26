#!/bin/bash
# 実機での確かめ。使い方は .claude/skills/verify-app/SKILL.md
#   start [fresh] [light]  .app を作り直し、本物とは別のデータで、裏で起動する（fresh: データを消してから。light: ライト表示）
#   tty <番号> <書式>      番号番目（開いた順。1 から）のシェルの端末に、printf の書式で出力を流す
#   shells                 動いているシェルを、開いた順に出す
#   restart                アプリだけを終えて、作り直さずに開き直す（シェルは動き続ける）
#   stop                   start で起動したものだけを、シェルごと終える
set -euo pipefail
cd "$(dirname "$0")/.."
work=$PWD/target/verify
pid_file=$work/pid
home=$work/home
# mise run build の .app は、使っている最中かもしれないので、別の所に作る
build=$work/build

app_pid() {
  local pid
  pid=$(cat "$pid_file" 2>/dev/null) || { echo "起動していない。先に start する" >&2; exit 1; }
  # 番号がほかのプロセスに使い回されていたり、普段のデータで開いた同じ .app だったりしたら、触らない
  case "$(ps -Eww -o command= -p "$pid")" in
    "$build"/release/bundle/*" HOME=$home "*) echo "$pid" ;;
    *) echo "start で起動したものが見つからない（もう終わっている）" >&2; exit 1 ;;
  esac
}

shells() {
  local pid
  pid=$(host_pid) || return 0
  pgrep -P "$pid" | sort -n || true
}

# pgrep に渡す正規表現のうち、作業場所の名前は文字どおりに探す
literal() { printf %s "$1" | sed -E 's/[][\\.^$*+?(){}|]/\\&/g'; }
launched() { pgrep -nf "^$(literal "$1")/Contents/MacOS/"; }
# シェルを持つ裏のプロセス。アプリを終えても残る
host_pid() { pgrep -f "^$(literal "$home")/Library/Application Support/[^/]+/terminals/terminal-host "; }

stop() {
  quit
  local host shell tty
  host=$(host_pid) || return 0
  # 合図を無視して動いているものも残さないように、シェルの端末ごと止める（pkill -t は、この macOS では何も見つけない）
  for shell in $(shells); do
    tty=$(ps -o tty= -p "$shell" | tr -d ' ') || continue
    case $tty in ttys*) ps -o pid= -t "$tty" | xargs kill -KILL || true ;; esac
  done
  # launchd の登録ごと止める。名前は、起動したときの環境変数にある
  ps -Eww -o command= -p "$host" | tr ' ' '\n' | sed -n 's/^XPC_SERVICE_NAME=//p' | xargs -n 1 launchctl remove
}

quit() {
  [ -e "$pid_file" ] || return 0
  local pid
  if pid=$(app_pid 2>/dev/null); then kill "$pid"; fi
  rm -f "$pid_file"
}

# 普段のアプリと変えるもの。ID が同じだと、通知の許可などを分け合ってしまう。
# 更新の配布先は、この Mac の中（scripts/e2e/update.mjs がふりをする）。作業場所ごとに、番号と鍵を分ける
configure() {
  mkdir -p "$work"
  mise run install
  [ -e "$work/update.key" ] || ui/node_modules/.bin/tauri signer generate --ci -w "$work/update.key" > /dev/null
  local port=$((20000 + $(printf %s "$work" | cksum | cut -d ' ' -f 1) % 10000))
  printf '{"identifier":"local.verify.desktop","plugins":{"updater":{"pubkey":"%s","endpoints":["http://127.0.0.1:%s/latest.json"],"dangerousInsecureTransportProtocol":true,"requireSignedVersion":true}}}' \
    "$(cat "$work/update.key.pub")" "$port" > "$work/app.json"
}

start() {
  stop
  configure
  CARGO_TARGET_DIR=$build mise run build --config "$work/app.json"
  local app app_args=()
  app=$(echo "$build"/release/bundle/macos/*.app)
  for word in "$@"; do
    case $word in
      fresh) rm -rf "$home" ;;
      light) app_args=(--args -NSRequiresAquaSystemAppearance YES) ;;
      *) echo "知らない指定: $word" >&2; exit 1 ;;
    esac
  done
  # 空白と日本語の入ったフォルダも、いつも試す
  mkdir -p "$home/work/web-app" "$home/work/日本語 フォルダ"
  local id
  id=$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")
  cargo run -q -p app-core --example seed -- "$home/Library/Application Support/$id" "$home"/work/*
  launch "$app" ${app_args[@]+"${app_args[@]}"}
}

launch() {
  local app=$1
  shift
  # open は、呼んだシェルの環境変数をアプリに渡す。PATH が渡ると、本物の claude などが動いてしまう
  env PATH=/usr/bin:/bin:/usr/sbin:/sbin open -g -n --env "HOME=$home" "$app" "$@"
  sleep 2
  launched "$app" > "$pid_file" || true
  app_pid > /dev/null
  echo "起動した: pid $(cat "$pid_file")、データ $home"
}

case ${1:-} in
  start) shift; start "$@" ;;
  launched) launched "$(echo "$build"/release/bundle/macos/*.app)" ;;
  stop) stop ;;
  restart)
    app_pid > /dev/null
    quit
    sleep 1
    launch "$(echo "$build"/release/bundle/macos/*.app)"
    ;;
  shells) shells ;;
  tty)
    shell=$(shells | sed -n "${2}p")
    [ -n "$shell" ] || { echo "$2 番目のシェルは無い" >&2; exit 1; }
    # shellcheck disable=SC2059
    printf "$3" > "/dev/$(ps -o tty= -p "$shell" | tr -d ' ')"
    ;;
  *) sed -n '2,8p' "$0"; exit 1 ;;
esac
