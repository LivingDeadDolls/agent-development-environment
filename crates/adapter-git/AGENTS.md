# adapter-git

責務: フォルダの git を読む。今は、`task` の `ProjectImages` を、GitHub の持ち主のアバターで実装する。

- ここでは通信しない。画像は、画面が URL から読む。
- git が無い・リポジトリでない・remote が無いのは、失敗ではなく「無い」。

試し方: `cargo test -p adapter-git`（本物の git を動かす）
