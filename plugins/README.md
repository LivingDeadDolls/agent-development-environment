# プラグインの作り方

フォルダを 1 つ作り、`plugin.toml` とスクリプトを入れるだけ。設定の「プラグイン」にある「フォルダを開く」で開くフォルダに置き、有効にすると使える。
アプリの中のターミナルからなら、`"$(dirname "$TASK_SOCKET")/plugins/hello/"` に作り、`"$TASK_CLI" plugin enable hello`。直したものは、すぐ反映される。
組み込みのもの（このフォルダの中）を、同じ名前でコピーして直すと、そちらが使われる。

```toml
# plugins/hello/plugin.toml
id = "hello"                      # フォルダと同じ名前。英小文字・数字・ハイフン
name = "あいさつ"                 # 画面に出す名前（ここから下の 6 つは省略できる）
version = "1.0.0"
author = "example"
detail = "新しいタブであいさつします。"
programs = ["hello"]              # このコマンドが動いているタブに、アイコンを出す
branch_run = "./branch.sh"        # worktree を作るとき、ブランチの名前を付ける。引数はタスクの名前。名前を 1 行で出す

[env]                             # 新しいタブの環境変数に足す。「./」で始まる値は、このフォルダからのパス
HELLO_HOME = "./data"             # PATH と、アプリが渡すもの（TASK_ で始まる）は変えられない

[[commands]]                      # CLI の `hello say` と、画面のメニューから呼べる
id = "say"
title = "あいさつする"
run = "./say.sh"                  # 実行できるファイル（chmod +x）。どの言語でもよい
menu = "tab-new"                  # 「+」の隣のメニューに出す（省略できる）
                                  # "tab" なら、programs のコマンドが動いているタブの、右クリックのメニュー。1 つ目の引数に、そのタブの番号が渡る

[[events]]                        # 決まったときに、自動で動かす（下の「出来事」）
on = "task-added"
run = "./welcome.sh"

[[settings]]                      # 設定の画面と `config set plugins.hello.word …` に出る
key = "word"
title = "言葉"
default = "こんにちは"            # 文字・整数・true / false。値の種類は、ここで決まる
# choices = ["こんにちは", "やあ"]  # この中から選ぶ。"" は「指定なし」と表示される
# choices_run = "./words.sh"      # 選択肢を調べる。1 行に 1 つ「値<タブ>表示名」を出す。引数は key。失敗したら choices を使う（choices も要る）
project = true                    # プロジェクトごとに変えられる
```

`name`・`title`・`detail` は、`title = { ja = "あいさつする", en = "Say hello" }` のように、言語ごとにも書ける。文字だけなら、どの言語でもそれが出る。選んだ言語のものが無ければ、英語が出る。
スクリプトが出す文は、`TASK_LANGUAGE` で分ける。

```sh
case $TASK_LANGUAGE in
  ja) echo "見つかりません" ;;
  *) echo "Not found" ;;
esac >&2
exit 1
```

配色（テーマ）だけのものなら、スクリプトは要らない。有効にしなくても、設定の「表示」の「テーマ」に並ぶ。CLI では `config set appearance.dark_theme hello.night`。

```toml
[[themes]]
id = "night"
title = "夜"
base = "dark"                     # dark か light。どちらのときに使うか

[themes.colors]                   # 書いた色だけが変わる。#rrggbb で書く
panel = "#1d2433"
blocked = "#ff9e64"
```

自分で使うだけなら、プラグインは要らない。設定の「表示」の「テーマを作成」で作れる。`config.toml` の `[themes.<名前>]` に同じ形（`id` は書かない）で入るので、色の表はそのまま写せる。

| 色 | 使う所 |
|---|---|
| `background`・`panel`・`raised` | 窓の地、ターミナルとダイアログ、ボタンや選んでいる行 |
| `text`・`muted`・`line` | 文字、補足の文字、枠線 |
| `accent`・`on_accent` | 強調の色と、その上の文字 |
| `focus` | キーボードのある所の枠と線。書かなければ `accent` と同じ |
| `blocked`・`done`・`error` | 確認待ち・完了・エラーの印（`error` は、失敗の知らせにも使う） |
| `match`・`match_current` | 検索で見つかった所と、そのうち今いる所の背景 |
| `black`・`red`・`green`・`yellow`・`blue`・`magenta`・`cyan`・`white` と、頭に `bright_` を付けた 8 つ | ターミナルの 16 色 |

`icon.svg`（か `icon.png`・`icon.webp`、256 KB まで）を入れると、メニューなどに出る。

```sh
#!/bin/sh
# plugins/hello/say.sh
set -eu
tab=$("$TASK_CLI" tab open)
"$TASK_CLI" tab send "$tab" "echo $("$TASK_CLI" quote "$PLUGIN_WORD")" --enter
# 中のターミナルから呼ばれたときは、使っているタブを前に出したままにする
[ -n "${TASK_TAB-}" ] || "$TASK_CLI" tab focus "$tab"
```

## スクリプトに渡るもの

| | |
|---|---|
| 引数 | `hello say a b` の `a b` が、そのまま渡る |
| `TASK_CLI` | アプリを操作するコマンド。できることは `"$TASK_CLI" help` |
| `TASK_ID`・`TASK_TAB` | 呼んだタスクとタブ。分からなければ無い。`tab open` などは、省略するとこのタスクになる。アプリの外から呼ぶときは `TASK_ID=3 … hello say` のように渡す |
| `TASK_PLUGIN_DATA` | プラグインが、覚えておきたいものを置くフォルダ |
| `TASK_LANGUAGE` | 画面の言語（`ja` か `en`） |
| `PLUGIN_<項目>` | 設定の値（項目の名前は大文字）。プロジェクトごとの値があれば、そちら |
| `SHELL` | 設定で選んだシェル。選んでいなければ、ログインシェル |
| 今いるフォルダ | CLI なら呼んだフォルダ、画面と出来事ならタスクのフォルダ |

標準出力が結果になり、終了コードが 0 でなければ失敗。標準エラー出力が、失敗の理由として出る。成功したときの標準エラー出力と、失敗したときの標準出力は、捨てる。
`branch_run` は、10 秒待って名前が出なければ、アプリがタスクの名前から付ける。使えない文字は直し、重なれば番号を付ける。何も出さなければ、付けないのと同じ。いくつものプラグインにあれば、先に有効にしたものを使う。
`choices_run` と `branch_run` の失敗は、画面には出ない。調べるときは、スクリプトの初めに `exec 2>>"$TASK_PLUGIN_DATA/log"` と書くと、ファイルに残る（失敗の理由は、画面に出なくなる）。

- 利用者のターミナルに打つ文字は、シェルに読まれる。設定の値や外から来た文字を混ぜるなら、`"$TASK_CLI" quote <文字>…` で囲む（制御文字も除く。Ctrl-C は、囲んでいても行を打ち切る）。
- 裏に残すもの（`&`）は、出力を切る（`>/dev/null 2>&1 &`）。つないだままだと、それが終わるまで呼び出しが戻らない。
- `.zshrc` などで足した PATH は、スクリプトには無い。そこにあるコマンドは、タブを開いて中で動かす。
- 呼んだ側を途中で止めても（Ctrl-C など）、スクリプトは最後まで動く。
- ほかのプラグインも `"$TASK_CLI" <プラグイン> <操作>` で呼べる。
- 動かしたプログラムが作業中か、終わったかは、`"$TASK_CLI" tab list` の最後の列で分かる（OSC 7501 で知らせるものだけ。Claude Code・Codex など）。`done` と `error` は、人がそのタブを見ると消える。待つなら、`working` になった後に、2 秒続けて `working` でも `blocked` でもなくなるまで（作業の途中で、一瞬だけ `done` になるものがある）。裏の作業が残っている間は `working` のままのものもあるので、待つ時間に上限を付ける。何をしているかの説明は、`tab list --json` の `message` に出る。最後の `done`・`error` は、見た後も `result` に残る。
- ふつうのコマンドの終わりは、コマンドの最後でファイルに書かせて待つ（`$?` は fish では使えず、コマンドごと動かない）。`tab list` の「動いているコマンド」は、始まる前や合間にも空になる。

  ```sh
  f=$(mktemp -d)/code; to=$("$TASK_CLI" quote "$f")
  "$TASK_CLI" tab send "$tab" "npm test && echo 0 > $to || echo 1 > $to" --enter
  for _ in $(seq 600); do [ -s "$f" ] && break; sleep 1; done  # Ctrl-C で止められると書かれないので、上限を付ける
  ```

## 出来事

`[[events]]` に書いたスクリプトは、プラグインが有効な間、`on` に書いたときに自動で動く。引数は無く、画面には何も出ない。見せたいものと長くかかるものは、タブを開いて中で動かす。

| `on` | いつ |
|---|---|
| `task-added` | タスクを作った後。worktree を作るなら、それができた後。`task add --wait` は、これが全部終わるまで待つ（失敗したものがあれば、タスクは残して、失敗で終わる） |
| `task-removing` | タスクを消す前。タブも worktree も、まだある。終わるのを 10 秒まで待ってから消す（失敗しても消す）。結局消せなければ、次に消すときに、また動く |
| `tab-blocked`・`tab-done`・`tab-error` | タブの中のプログラムが、確認待ち・完了・エラーになって、1〜2 秒続いたとき（OSC 7501 で知らせるものだけ）。人が見ているタブでも動く |

| 環境変数 | |
|---|---|
| `TASK_EVENT` | `on` の名前。1 つのスクリプトで、いくつもの出来事を受けられる |
| `TASK_ID`・`TASK_TAB` | どのタスク・タブのことか。`TASK_TAB` は、`tab-` で始まるものだけ |
| `TASK_WORKTREE` | タスク専用の worktree のフォルダ。無いタスクと、`task-removing` で worktree を残すときは、無い |

```sh
#!/bin/sh
# 確認待ちと完了を、声でも知らせる（tab-blocked と tab-done の両方に書く）
case $TASK_EVENT in
  tab-blocked) say "確認待ちです" ;;
  tab-done) say "終わりました" ;;
esac
```

worktree を作った後に、決めたコマンドをタブで動かす例は、組み込みの [setup](setup)。

- 1 つの出来事で動くのは 1 回だけで、失敗してもやり直さない。途中でアプリを終えると、スクリプトは最後まで動くが、CLI は失敗する（終了コード 3）。アプリを終えている間に変わった状態では、開き直しても動かない。
- 失敗した理由（標準エラー出力の終わり）は、設定ファイルの隣の `log.txt` に残る。10 分で終わらないものは、中で動かしたものごと止める。1 つのプラグインで同時に動くのは 32 個までで、超えた分は動かない。
- スクリプトが CLI で作ったタスクとタブのことでは、同じプラグインの同じ出来事は、もう動かない。タブに打ち込んだコマンドのしたことは見分けられず、また動くので、終わらなくならないように書く。
- 出来事のスクリプトからの `tab focus` と `task open` は、何もしない（人が打っている途中で画面を切り替えると、続きが別のタブに入る）。見てほしいときは、下の通知を出す。

## 通知

`"$TASK_CLI" notice show <タイトル> --detail <本文>` で、アプリの通知を出せる。出す場所と音は、設定の「通知」に従う。押すと、`--tab` か `--task` の所（書かなければ、今いるタブかタスク）に移る。同じ所の同じタイトルのものは、新しいものに替わる。

- 作業の状態の通知と違い、見ているタブのことでも出る。
- 本文は、「内容を表示」がオフのときは出ない。人に見せたくないことは、タイトルではなく本文に書く。
- タブの中からも使える。長いコマンドの後ろに付ける例: `pnpm install && "$TASK_CLI" notice show 終わりました`
