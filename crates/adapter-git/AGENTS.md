# adapter-git

責務: 作業フォルダの変更（`changes` の型）を、`git` コマンドで読み、変える。

- 読むもの（`status.rs`・`diff.rs`・`log.rs`）は `Look`、頼まれたこと（`Hand`。ほかのファイル）は `act` で呼ぶ。違いは `crates/git-command/AGENTS.md`。
- 画面から来るパスとコミットの番号は、そのまま信じない。操作は、今の様子を読み直して、まだそこにあるものだけにする（`Hand::pick`）。
- ほかの git（エージェントのものなど）がロックを持っている間は、少し待ってやり直す。ロックのファイルは消さない。
- git に任せると、作業が失われるもの:
  - `git restore <消したファイル>`: 同じ名前のフォルダができていると、中身ごと（無視しているものも）消す。断る。
  - `git reset`（ステージを外す）: 途中のマージまで、無かったことになる。`git restore --staged` を使う。
  - `git add -A`: ぶつかったものを直したことにし、中にある別のリポジトリの番号を入れる。1 つずつ渡す。
  - `git push --force-if-includes`: 先端を指定した `--force-with-lease` と一緒だと、何も見ない。自分で見る（`had`）。
- 破棄と、途中の操作の中止は、先に控えを残す（`discard.rs`）。

試し方: `cargo test -p adapter-git`（本物の git を使う。通信はしない）
