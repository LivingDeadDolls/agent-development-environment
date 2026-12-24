# adapter-project-image

責務: `task` の `ProjectImages` を、プロジェクトのフォルダの中の画像（favicon やアプリのアイコン）で実装する。

- 画面で直に描くと、細工した画像でアプリ全体が固まる。描く手間の読めないものは、別のプロセス（`sips`）で PNG にしてから渡す。
- 通信しない。外の画像（GitHub のアバターなど）は使わない。
- 決まった置き場所だけを見る。フォルダの中を探し回らない（大きいリポジトリで遅くなる）。

試し方: `cargo test -p adapter-project-image`
