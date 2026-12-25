# adapter-git

責務: 作業フォルダの変更（`changes` の型）を、`git` コマンドで読み、変える。

- 読むもの（`status.rs`・`diff.rs`・`log.rs`）は `Look`、頼まれたこと（`Hand`。ほかのファイル）は `act` で呼ぶ。違いは `crates/git-command/AGENTS.md`。
- 作業フォルダと比べるものには、いつも `--ignore-submodules=dirty`（`INNER`）を付ける。付けないと、サブモジュールの中で git が動き、そちらの設定に書かれたプログラムも動く（`Look` が止めているのは、上のリポジトリのものだけ）。
- 画面から来るパスとコミットの番号は、そのまま信じない。操作は、今の様子を読み直して、まだそこにあるものだけにする（`Hand::pick`）。
- ほかの git（エージェントのものなど）がロックを持っている間は、少し待ってやり直す。ロックのファイルは消さない。
- git に任せると、作業が失われるもの:
  - `git restore <消したファイル>`: 同じ名前のフォルダか、入っていたフォルダの名前のファイルができていると、中身ごと（無視しているものも）消す。控えに入らないものがあれば、断る。
  - `git switch`・`git merge`・`git rebase`: 無視しているファイル（`.env` など）が相手にあると、黙って上書きする。断る（`keeps_ignored`）。
  - `git switch`: どのブランチにもいない間にしたコミットは、どこからもたどれなくなる。断る（`rooted`）。
  - `git checkout --theirs <サブモジュール>`: 何もせずに成功する。番号を `update-index` で決める。
  - `git reset`（ステージを外す）: 途中のマージまで、無かったことになる。`git restore --staged` を使う。
  - `git add -A`: ぶつかったものを直したことにし、中にある別のリポジトリの番号を入れる。1 つずつ渡す。
  - `git push --force-if-includes`: 先端を指定した `--force-with-lease` と一緒だと、何も見ない。自分で見る（`had`）。
- 破棄と、途中の操作の中止は、先に控えを残す（`discard.rs`）。ほかの git を待ったら、控えから取り直す（待つ間に書き換わる）。
- 会話の記録（`checkpoints.rs`）は、写しの index で tree を作り、`refs/chat-checkpoints/<データの印>/<会話>` から指す。コミットにはしない（`git log --all` に出る）。中身を残していないファイルを、戻したり消したりしない。

試し方: `cargo test -p adapter-git`（本物の git を使う。通信はしない）
