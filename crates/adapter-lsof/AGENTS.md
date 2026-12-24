# adapter-lsof

責務: 待ち受けているポート（開発サーバーなど）を macOS の `lsof` に聞き、頼まれたものを止める。

- 見えるのは、この利用者のプロセスだけ（`sudo` で動かしたものは見えず、止められない）。
- どのターミナルのものかは知らない。突き合わせるのは `app-core`（`servers.rs`）。

試し方: `cargo test -p adapter-lsof`（本物のポートを開く）
