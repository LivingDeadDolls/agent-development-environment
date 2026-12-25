# task

責務: プロジェクトとタスクの一覧。タスクの作業フォルダを答える（自分の worktree か、プロジェクトのフォルダ）。新しいタスクを使えるようにするまでの、残っていることと進み具合（`making.rs`）。プロジェクトを選ばずに始めたタスクは、プロジェクトの中のただのフォルダで作業する（`Worktrees::is_plain`）。

やらないこと:
- 保存の方法を知らない。`TaskRepository`（port）を実装するのは `adapter-sqlite`。
- git を知らない。`Worktrees`（port）を実装するのは `adapter-git-worktree`。
- ターミナルやエージェントを知らない。つなぐのは `app-core`。

試し方: `cargo test -p task`
