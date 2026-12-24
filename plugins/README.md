# プラグインの作り方

フォルダを 1 つ作り、`plugin.toml` とスクリプトを入れるだけ。設定の「プラグイン」にある「フォルダを開く」で開くフォルダに置き、有効にすると使える。
アプリの中のターミナルからなら、`"$(dirname "$TASK_SOCKET")/plugins/hello/"` に作り、`"$TASK_CLI" plugin enable hello`。直したものは、すぐ反映される。
組み込みのもの（このフォルダの中）を、同じ名前でコピーして直すと、そちらが使われる。

```toml
# plugins/hello/plugin.toml
id = "hello"                      # フォルダと同じ名前。英小文字・数字・ハイフン
name = "あいさつ"                 # 画面に出す名前（ここから下の 8 つは省略できる）
version = "1.0.0"
author = "example"
detail = "新しいタブであいさつします。"
programs = ["hello"]              # このコマンドが動いているタブに、アイコンを出す
branch_run = "./branch.sh"        # worktree を作るとき、ブランチの名前を付ける。引数はタスクの名前。名前を 1 行で出す
agent_run = "./agent.sh"          # 会話の画面の相手をする（下の「会話の相手」）
agent_setup = "./setup.sh"        # 足りないものを入れる。利用者がボタンを押したときだけ動く

[env]                             # 新しいタブの環境変数に足す。「./」で始まる値は、このフォルダからのパス
HELLO_HOME = "./data"             # PATH と、アプリが渡すもの（TASK_ で始まる）は変えられない

[[commands]]                      # CLI の `hello say` と、画面のメニューから呼べる
id = "say"
title = "あいさつする"
run = "./say.sh"                  # 実行できるファイル（chmod +x）。どの言語でもよい
menu = "tab-new"                  # 「+」の隣のメニューに出す（省略できる）
                                  # "tab" なら、programs のコマンドが動いているタブの、右クリックのメニュー。1 つ目の引数に、そのタブの番号が渡る
# choices = "word"                # メニューでは、設定 word の選択肢を横に並べ、選んだ値を最後の引数で渡す。選べるものが 1 つだけなら、並べない

[[settings]]                      # 設定の画面と `config set plugins.hello.word …` に出る
key = "word"
title = "言葉"
default = "こんにちは"            # 文字・整数・true / false。値の種類は、ここで決まる
# choices = ["こんにちは", "やあ"]  # この中から選ぶ。"" は「指定なし」と表示される
# choices_run = "./words.sh"      # 選択肢を調べる。1 行に 1 つ「値<タブ>表示名」を出す。引数は key。失敗したら choices を使う（choices も要る）
project = true                    # プロジェクトごとに変えられる

[[pages]]                         # タブとして開く、HTML のページ。CLI では `tab open --kind hello.main`
id = "main"
title = "あいさつ帳"
file = "./page/index.html"        # このフォルダの中の HTML
menu = "tab-new"                  # 「+」の隣のメニューに出す（省略できる）

[sidebar]                         # サイドバーの下に、短い行を出す
run = "./rows.sh"                 # 行を出す（下の「サイドバーの行」）
every = 300                       # 何秒ごとに動かすか（10 以上）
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

## サイドバーの行

`run` は、1 行に 1 つ「見出し<タブ>値<タブ>割合<タブ>説明<タブ>色」を出す。描くのはアプリで、文字の色や HTML は使えない。

```sh
printf '%s\t%s\t%s\t%s\t%s\n' 'テスト' '18 / 20' 90 '2 件が失敗しています' warning
```

- 見出しのほかは、空でよい。割合（0〜100）があれば棒を出し、説明は乗せると出る。色は `warning` か `error`。12 行まで。
- タスクを切り替えたときと、`every` 秒ごとに動く。窓が見えていない間は動かない。時間のかかるものは、結果を `$TASK_PLUGIN_DATA` に保存しておき、新しいうちはそれを出す（例: [usage](usage/usage.sh)）。
- 60 秒で打ち切る。失敗すると、プラグインの名前と「取得できません」が出て、乗せると理由が分かる。CLI では `plugin rows <名前>` で同じものを見られる。

## HTML のページ

ページは、アプリの画面とは切り離して開く。使えるのは、このフォルダの中のファイル（`<script src="main.js">` など。パスはページから見たもの）と、ページに直に書いたものだけで、外のサイト・アプリの画面・ほかのプラグイン・利用者のファイルには触れない。要るものは、このプラグインのコマンドに頼む。

```js
const text = await plugin.run('list', 'a b'); // コマンド（[[commands]] の id）を動かし、出力を文字で受け取る。失敗すると、理由で reject する
await plugin.save({ open: 3 });               // このタブに覚えておく（JSON にできるもの。64 KB まで）。アプリを開き直しても残る
const { open } = (await plugin.load()) ?? {}; // 覚えたもの。まだ無ければ null
```

- 何も書かなければ、背景・文字の色・フォントは、アプリと同じになる。色は CSS の変数で使え、テーマを変えると付いてくる: `--bg`（窓の地）・`--panel`（ページの地）・`--raised`（ボタンなど）・`--fg`・`--muted`・`--line`・`--accent`・`--on-accent`（強調の上の文字）・`--focus`・`--warn`・`--err`・`--done`。
- 別のタブやタスクに移っても、書きかけのものは残る（隠れている間も動き続ける。`focus()` を呼んでも、見えるまでキーボードは渡らない）。直したファイルは、タブを開き直すと反映される。
- ⌃Tab（次のタブ）は、アプリが受け取る。右クリックのメニューは出ない（ページで作れば出せる）。`alert()` と、別の窓やリンク先を開くことはできない。

## 会話の相手

`agent_run` は、標準入出力で [ACP](https://agentclientprotocol.com)（Agent Client Protocol の v1。1 行に 1 つの JSON-RPC 2.0）を話すスクリプト。会話 1 つに 1 つ、タスクのフォルダで動く。ACP を話せるエージェントなら、`exec 本体` だけでよい。

- 標準出力には、ACP のほかに何も書かない。説明は標準エラー出力へ（始められなかったときに、終わりの部分が画面に出る）。
- 足りないものがあって始められないなら、理由を標準エラー出力に書いて、**終了コード 3** で終わる。画面に「インストール」のボタンが出て、押すと `agent_setup` が動き、もう一度 `agent_run` を動かす。
- 新しい会話を始めるときの値は、エージェントを動かす前に、1 行で書ける: `{"jsonrpc":"2.0","method":"_options","params":{"model":"opus"}}`。名前と値は、エージェントが選ばせるもの（`configOptions` の `id`。無ければ `mode`）。その値にできなければ、会話の中で知らせる（会話では使えない設定があるときも、設定の名前と値を同じ形で書くと、知らせになる）。
- 標準入力が閉じたら終わる。残っていれば、中で動かしたものごと止められる。
- 画面に出すもの（モデルなどの選ぶもの、許可の選択肢、質問）は、エージェントが ACP で伝えたものだけで決まる。使わないもの: `fs`・`terminal`・`mcpServers`。

## スクリプトに渡るもの

| | |
|---|---|
| 引数 | `hello say a b` の `a b` が、そのまま渡る |
| `TASK_CLI` | アプリを操作するコマンド。できることは `"$TASK_CLI" help` |
| `TASK_ID`・`TASK_TAB` | 呼んだタスクとタブ。分からなければ無い。`tab open` などは、省略するとこのタスクになる。アプリの外から呼ぶときは `TASK_ID=3 … hello say` のように渡す |
| `TASK_PLUGIN_DATA` | プラグインが、覚えておきたいものを置くフォルダ |
| `TASK_LANGUAGE` | 画面の言語（`ja` か `en`） |
| `PLUGIN_<項目>` | 設定の値（項目の名前は大文字）。プロジェクトごとの値があれば、そちら |
| 今いるフォルダ | CLI なら呼んだフォルダ、画面ならタスクのフォルダ |

標準出力が結果になり、終了コードが 0 でなければ失敗。標準エラー出力が、失敗の理由として出る。成功したときの標準エラー出力と、失敗したときの標準出力は、捨てる。
`branch_run` は、10 秒待って名前が出なければ、アプリがタスクの名前から付ける。使えない文字は直し、重なれば番号を付ける。何も出さなければ、付けないのと同じ。いくつものプラグインにあれば、先に有効にしたものを使う。
`choices_run` と `branch_run` の失敗は、画面には出ない。調べるときは、スクリプトの初めに `exec 2>>"$TASK_PLUGIN_DATA/log"` と書くと、ファイルに残る（失敗の理由は、画面に出なくなる）。

- 利用者のターミナルに打つ文字は、シェルに読まれる。設定の値や外から来た文字を混ぜるなら、`"$TASK_CLI" quote <文字>…` で囲む（制御文字も除く。Ctrl-C は、囲んでいても行を打ち切る）。
- 裏に残すもの（`&`）は、出力を切る（`>/dev/null 2>&1 &`）。つないだままだと、それが終わるまで呼び出しが戻らない。
- `.zshrc` などで足した PATH は、スクリプトには無い。そこにあるコマンドは、タブを開いて中で動かす。
- 呼んだ側を途中で止めても（Ctrl-C など）、スクリプトは最後まで動く。
- ほかのプラグインも `"$TASK_CLI" <プラグイン> <操作>` で呼べる。
- 動かしたプログラムが作業中か、終わったかは、`"$TASK_CLI" tab list` の最後の列で分かる（OSC 7501 で知らせるものだけ。Claude Code・Codex など）。`done` と `error` は、人がそのタブを見ると消える。待つなら、`working` になった後に、2 秒続けて `working` でも `blocked` でもなくなるまで（作業の途中で、一瞬だけ `done` になるものがある）。裏の作業が残っている間は `working` のままのものもあるので、待つ時間に上限を付ける。何をしているかの説明は、`tab list --json` の `message` に出る。
- 動いているプログラムのタブには、短い文字を付けられる（`"$TASK_CLI" tab label <タブ> <文字>`。使っているアカウントの名前など）。タブの名前の後ろに出て、プログラムが終わると消える。動き始める前は断られるので、`tab list` の「動いているコマンド」に出るのを待ってから付ける。
- ふつうのコマンドの終わりは、コマンドの最後でファイルに書かせて待つ（`$?` は fish では使えず、コマンドごと動かない）。`tab list` の「動いているコマンド」は、始まる前や合間にも空になる。

  ```sh
  f=$(mktemp -d)/code; to=$("$TASK_CLI" quote "$f")
  "$TASK_CLI" tab send "$tab" "npm test && echo 0 > $to || echo 1 > $to" --enter
  for _ in $(seq 600); do [ -s "$f" ] && break; sleep 1; done  # Ctrl-C で止められると書かれないので、上限を付ける
  ```
