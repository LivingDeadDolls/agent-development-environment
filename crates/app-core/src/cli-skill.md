---
name: {name}
description: {app}（プロジェクトとタスクごとにターミナルのタブを持つ、macOS のアプリ）を、同梱の CLI で操作する。{app} のプロジェクト・タスク・タブを一覧する・作る・名前を変える・消すとき、タブでコマンドを動かして出力を読むとき、タブを分割するとき、別のタブのエージェントに仕事を任せて様子を見るとき、設定を変えるとき、「{app} のタスクに追加して」「{app} のタブで動かして」「このタスクの名前を変えて」と言われたとき、または環境変数 TASK_CLI のあるターミナル（{app} の中）で今のタスクやタブを扱うときに使う。
---

# {app} を CLI で操作する

## 呼び方

```sh
cli=${TASK_CLI:-{cli}}
"$cli" help
```

- `TASK_CLI` は、{app} の中のターミナルにだけある。外からでも、上の場所のもので操作できる。どちらも、アプリが起動していないと終了コード 3 で終わる。
- `help` に、できることの全部がある。ここに無いことや、引数で断られたことは、`help` で確かめる。使えるプラグインのコマンドも、その最後に出る。
- 一覧はタブ区切りの 1 行に 1 件。`--json` を付けると JSON。終了コードは 0 が成功、1 が失敗、2 が書き方の間違い、3 が未起動。
- `--` で始まる値は、前に `--` を置いて渡す（`tab send 3.7 -- --help`）。

## 今いる所

| 変数 | 中身 |
|---|---|
| `TASK_ID` | タスクの番号 |
| `TASK_TAB` | タブ。`3.7` のような番号（タスク 3 のタブ） |

中のターミナルでは、番号を省くと、今いるタスクやタブになる。外では、`--task`・`--project` で必ず指定する。

```sh
"$cli" project list   # 番号、表示名、フォルダ
"$cli" task list      # 番号、プロジェクト、名前、worktree のフォルダ
"$cli" tab list       # 番号、前に出ているか、動いているコマンド、状態
```

## タスクを作る

```sh
id=$("$cli" task add 'タスクの名前' --project 1)              # プロジェクトのフォルダで作業する
id=$("$cli" task add 'タスクの名前' --project 1 --worktree)   # 専用の worktree とブランチを作る
"$cli" task rename "$id" '新しい名前'
```

worktree は、origin の既定のブランチの最新から作る。手元だけの変更は入らない。作るのに 10 秒ほどかかることがある。

## タブでコマンドを動かす

```sh
tab=$("$cli" tab open --task "$id")      # 後ろで開く。利用者が見ているタブは、そのまま
"$cli" tab send "$tab" 'npm run dev' --enter
"$cli" tab read "$tab" --lines 50        # 流れて消えた分も含めた、最後の 50 行
"$cli" tab split "$tab" --side down      # 並べて開く
"$cli" tab focus "$tab"                  # 画面に出す
```

終わりを待つなら、終わったときにファイルへ書かせる。`tab list` の「動いているコマンド」は、始まる前や合間にも空になるので、終わりの判断に使わない。

```sh
done=$(mktemp -d)/code; to=$("$cli" quote "$done")
"$cli" tab send "$tab" "npm test && echo 0 > $to || echo 1 > $to" --enter
for _ in $(seq 600); do [ -s "$done" ] && break; sleep 1; done; cat "$done"
```

設定の値やファイル名などを混ぜて打ち込むときは、`"$cli" quote <文字>` で囲む。

## エージェントに任せる

使えるエージェントは `"$cli" command list` に出る（`<名前> start` など）。新しいタブで始まり、その番号が返る。

```sh
TASK_ID=$id "$cli" <名前> start '指示'
```

様子は `tab list` の最後の列で分かる: `working`（作業中）・`blocked`（人の答えを待っている）・`done`・`error`。`done` と `error` は、利用者がそのタブを見ると消える。何をしているかは `tab read` で読む。

## 設定を変える

```sh
"$cli" config list
"$cli" config set terminal.font_size 14   # config reset <項目> で元に戻る
```

## 守ること

- 利用者が開いたタブには、頼まれずに打ち込まない・閉じない。
- `blocked` のタブに `tab send` で代わりに答えない。利用者に伝える。
- 自分で開いたタブは、用が済んだら `tab close` で閉じる。結果を見せたいものは残す。
- 消すこと（`task remove`・`project remove`・動いているタブの `tab close`）は、利用者に確かめてから行う。断られても、確かめずに `--force` を付けない。worktree も一緒に消え、`.env` など `.gitignore` で除いたファイルは、断られずに消える。
