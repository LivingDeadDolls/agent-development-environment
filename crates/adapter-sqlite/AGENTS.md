# adapter-sqlite

責務: `task` の `TaskRepository`、`layout` の `LayoutRepository`、`chat` の `ChatRepository`、`changes` の `ReviewRepository`、`files` の `Drafts` と `Recents`、`browser` の `Records` を SQLite で実装する。表の形と、古い版からの移し替え。

- 表を変えるときは `STEPS` の末尾に 1 つ足す。出した手順は書き換えない（利用者の手元の DB は、もうそれで作られている）。
- 知らない（新しい）版の DB には触らない。

やらないこと: 一覧の規則（名前の空白を断るなど）。それは `task` に置く。

試し方: `cargo test -p adapter-sqlite`
