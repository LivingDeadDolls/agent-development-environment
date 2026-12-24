# adapter-git-worktree

責務: `task` の `Worktrees` を、`git` コマンドで実装する。タスクごとに worktree とブランチを用意し、片付ける。

- 置き場所は、プロジェクトのリポジトリの隣の `<名前>.worktrees/`。起点は、origin の既定のブランチの最新（取れなければ、手元にある分）。
- git が無視しているファイルは、`.worktreeinclude` に書いたものだけを写す（`include.rs`）。照合は git に任せる。写せなくても、worktree は残して知らせる。
- 失うものがあれば、消さない: コミットしていない変更（まだ足していないファイルや、`update-index` で隠したものも）、どのブランチにも無いコミット、中にある別の worktree、取得したサブモジュール。
- 消すときは、隣に移して、登録を外してから、中身を消す。`git worktree remove` に中身を消させると、途中で失敗したときに、登録だけが消えた半端なフォルダが残る。
- `git worktree prune` は使わない。今見えていないだけの、ほかの worktree の登録まで消える。
- `git branch -d` に任せない。push しただけで取り込み済みとみなす。
- `worktree add` に時間の上限を付けない。大きいリポジトリやフックで長くかかり、途中で止めると残骸になる。
- パスは、`real` でそろえてから比べる（リンク・濁点の形・大文字小文字が、git の返すものと違うことがある）。
- git が無視しているファイル（.env・node_modules など）は、フォルダと一緒に消える（確認の画面に書いてある）。
- リポジトリのフック（post-checkout など）は、ふつうの git と同じように動かす（Git LFS などが使う）。

試し方: `cargo test -p adapter-git-worktree`（本物の git を使う。通信はしない）
