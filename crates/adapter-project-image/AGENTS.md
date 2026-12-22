# adapter-project-image

責務: `task` の `ProjectImages` を、プロジェクトのフォルダの中の画像（favicon やアプリのアイコン）で実装する。

- 通信しない。外の画像（GitHub のアバターなど）は使わない。
- 決まった置き場所だけを見る。フォルダの中を探し回らない（大きいリポジトリで遅くなる）。

試し方: `cargo test -p adapter-project-image`
