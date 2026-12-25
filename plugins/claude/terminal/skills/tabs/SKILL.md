---
name: tabs
description: 今いるターミナルのアプリのタブ・タスク・プロジェクトを、環境変数 TASK_CLI の CLI で操作する。開発サーバーや長いコマンドを利用者に見える別のタブで動かすとき、ほかのタブの画面を読むとき、別のタブの Claude Code に仕事を任せるとき（専用の worktree で、この会話を分岐して、も）、「タブで開いて」「タスクに追加して」「タスクの名前を変えて」と言われたときに使う。
---

# タブとタスクを操作する

`"$TASK_CLI" help` で、できることの全部が出る（`help --json` は、コマンドごとに分けて出す）。変数が無ければ、このアプリの中ではないので使えない。
今いるタブは `$TASK_TAB`（`3.7` のような番号）、タスクは `$TASK_ID`。一覧は `"$TASK_CLI" tab list`・`task list`・`project list`。

## コマンドを別のタブで動かす

```sh
tab=$("$TASK_CLI" tab open)              # 利用者が使っているタブは、前に出たまま
"$TASK_CLI" tab send "$tab" 'npm run dev' --enter
"$TASK_CLI" tab read "$tab" --lines 50   # 出力を見る
```

終わりを待って、その出力だけを読む。成功したかも要るなら、終わったときにファイルへ書かせる（成功なら 0、失敗なら 1。`$?` は fish では使えず、コマンドごと動かない）。

```sh
at=$("$TASK_CLI" tab mark "$tab")
done=$(mktemp -d)/code; to=$("$TASK_CLI" quote "$done")
"$TASK_CLI" tab send "$tab" "npm test && echo 0 > $to || echo 1 > $to" --enter
"$TASK_CLI" tab wait "$tab"              # 終わると idle。600 秒か --seconds で諦めると working
"$TASK_CLI" tab read "$tab" --since "$at"; cat "$done"
```

`&` で裏に回したものは待たない。
終わらないもの（開発サーバーなど）は、`tab wait "$tab" --text 'ready in'`（打ち込んだ後の出力に、その文字が出るまで）か、`--quiet 3`（出力が 3 秒止まるまで）で待つ。

## 別の Claude Code に任せる

どれも、新しいタブで開いて、その番号を返す。モデルや権限モードは、利用者が決めた設定になる。

```sh
"$TASK_CLI" claude start '指示'              # 同じフォルダ
"$TASK_CLI" claude fork "$TASK_TAB" '指示'   # 同じフォルダで、ここまでの会話を引き継ぐ
# 同じファイルを触りそうなら、タスクを分けて、専用の worktree とブランチで
id=$("$TASK_CLI" task add 'タスクの名前' --worktree) && TASK_ID=$id "$TASK_CLI" claude start '指示'
```

アカウントは、今の会話と同じになる（別のプロジェクトのタスクなら、利用者がそこに決めたもの）。別のアカウントを頼まれたら、`claude start --account <名前> '指示'`（名前の一覧は `plugin choices claude config_dir`）。

worktree は、origin の既定のブランチの最新から作る。ほかのブランチやコミットから始めるなら `--base <ブランチ>`、今あるブランチの続きなら `--checkout <ブランチ>` を付ける（一覧は `project branches <プロジェクト>`）。コミットしていない変更は入らないので、要るなら同じフォルダで任せる。
作るのに 10 秒ほどかかることがあり、git で管理していないフォルダでは断られる。
`--wait` も付けると、依存のインストールなど、利用者が決めた準備が終わってから任せられる（何分もかかることがあるので、待つ時間の上限を延ばす。準備に失敗したら、タスクは残して、失敗で終わる）。

手が空くのは `tab wait "$tab"` で待てる（`done`・`error`・`idle` は終わり、`blocked` は人の答えを待っている）。
様子は `tab list` の最後の列（`working`・`blocked`・`done`・`error`。`done` と `error` は、利用者が見ると消える）と `tab read` で分かる。
結果を知らせてほしいときは、セッション間のメッセージで返すように、指示に書いておく。

## 鍵やパスワードが要るとき

会話の画面で動いているときは、文字で聞かずに、利用者に入力欄を出す。値は会話に残らない。

```sh
# 入力されるまで待つ（10 分まで。コマンドの時間の上限も、それより長くする）
file=$("$TASK_CLI" chat secret NPM_TOKEN --detail '何に使うか')
NPM_TOKEN="$(cat "$file")" npm publish   # 引数には入れない（ほかのプロセスから見える）
```

値を表示しない・ほかのファイルに書かない。断られたら（終了コードが 0 でない）、別の方法を相談する。

## 守ること

- 利用者が開いたタブには、頼まれずに打ち込まない・閉じない。
- `blocked` は、人の答えを待っている。`tab send` で代わりに答えず、利用者に伝える。
- 自分で開いたタブは、用が済んだら `tab close` で閉じる。結果を見せたいものは残す。
- 自分で作ったタスクは、利用者に確かめてから `task remove` で消す。worktree も一緒に消える（コミットしていない変更があれば断る）。`.env` など `.gitignore` で除いたファイルは、断らずに消える。
