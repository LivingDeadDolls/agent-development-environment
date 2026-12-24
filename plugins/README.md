# プラグインの作り方

フォルダを 1 つ作り、`plugin.toml` とスクリプトを入れるだけ。設定の「プラグイン」にある「フォルダを開く」で開くフォルダに置き、有効にすると使える。
組み込みのもの（このフォルダの中）を、同じ名前でコピーして直すと、そちらが使われる。

```toml
# plugins/hello/plugin.toml
id = "hello"                      # フォルダと同じ名前。英小文字・数字・ハイフン
name = "あいさつ"                 # 画面に出す名前（ここから下の 5 つは省略できる）
version = "1.0.0"
author = "example"
detail = "新しいタブであいさつします。"
programs = ["hello"]              # このコマンドが動いているタブに、アイコンを出す

[[commands]]                      # CLI の `hello say` と、画面のメニューから呼べる
id = "say"
title = "あいさつする"
run = "./say.sh"                  # 実行できるファイル（chmod +x）。どの言語でもよい
menu = "tab-new"                  # 「+」の隣のメニューに出す（省略できる）

[[settings]]                      # 設定の画面と `config set plugins.hello.word …` に出る
key = "word"
title = "言葉"
default = "こんにちは"            # 文字・整数・true / false。値の種類は、ここで決まる
# choices = ["こんにちは", "やあ"]  # この中から選ぶ。"" は「指定なし」と表示される
# choices_run = "./words.sh"      # 選択肢を調べる。1 行に 1 つ「値<タブ>表示名」を出す。引数は key。失敗したら choices を使う（choices も要る）
project = true                    # プロジェクトごとに変えられる
```

配色だけのものなら、スクリプトは要らない。有効にしなくても、設定の「表示」の「ライトの配色」「ダークの配色」に並ぶ。CLI では `config set appearance.dark_theme hello.night`。

```toml
[[themes]]
id = "night"
title = "夜"
base = "dark"                     # dark か light。どちらのときに使うか

[themes.colors]                   # 書いた色だけが変わる。#rrggbb で書く
panel = "#1d2433"
blocked = "#ff9e64"
```

| 色 | 使う所 |
|---|---|
| `background`・`panel`・`raised` | 窓の地、ターミナルとダイアログ、ボタンや選んでいる行 |
| `text`・`muted`・`line` | 文字、補足の文字、枠線 |
| `accent`・`on_accent` | 強調の色と、その上の文字 |
| `blocked`・`done`・`error` | 確認待ち・完了・エラーの印（`error` は、失敗の知らせにも使う） |
| `match`・`match_current` | 検索で見つかった所と、そのうち今いる所の背景 |
| `black`・`red`・`green`・`yellow`・`blue`・`magenta`・`cyan`・`white` と、頭に `bright_` を付けた 8 つ | ターミナルの 16 色 |

`icon.svg`（か `icon.png`・`icon.webp`、256 KB まで）を入れると、メニューなどに出る。

```sh
#!/bin/sh
# plugins/hello/say.sh
# 打つ文字はシェルに読まれるので、値は囲み、制御文字は除く
quote() { printf "'%s'" "$(printf %s "$1" | tr -d '\000-\037\177' | sed "s/'/'\\\\''/g")"; }
tab=$("$TASK_CLI" tab open)
"$TASK_CLI" tab send "$tab" "echo $(quote "$PLUGIN_WORD")" --enter
"$TASK_CLI" tab focus "$tab"
```

## スクリプトに渡るもの

| | |
|---|---|
| 引数 | `hello say a b` の `a b` が、そのまま渡る |
| `TASK_CLI` | アプリを操作するコマンド。できることは `"$TASK_CLI" help` |
| `TASK_ID`・`TASK_TAB` | 呼んだタスクとタブ。分からなければ無い。`tab open` などは、省略するとこのタスクになる |
| `TASK_PLUGIN_DATA` | プラグインが、覚えておきたいものを置くフォルダ |
| `PLUGIN_<項目>` | 設定の値（項目の名前は大文字）。プロジェクトごとの値があれば、そちら |
| 今いるフォルダ | CLI なら呼んだフォルダ、画面ならタスクのフォルダ |

標準出力が結果になり、終了コードが 0 でなければ失敗。標準エラー出力が、失敗の理由として出る。

- 利用者のターミナルに打つ文字は、シェルに読まれる。設定の値や外から来た文字を混ぜるなら、引用符で囲み、制御文字を除く（上の `quote`。Ctrl-C は、囲んでいても行を打ち切る）。
- 裏に残すもの（`&`）は、出力を切る（`>/dev/null 2>&1 &`）。つないだままだと、それが終わるまで呼び出しが戻らない。
- `.zshrc` などで足した PATH は、スクリプトには無い。そこにあるコマンドは、タブを開いて中で動かす。
- ほかのプラグインも `"$TASK_CLI" <プラグイン> <操作>` で呼べる。
- 動かしたプログラムが作業中か、終わったかは、`"$TASK_CLI" tab list` の最後の列で分かる（OSC 7501 で知らせるものだけ。Claude Code など）。
  完了（`done`）とエラー（`error`）は、利用者がそのタブを見ると 1 秒ほどで消える。終わるのを待つなら、`working` になってから、`working` でも `blocked` でもなくなるまで待つ。
