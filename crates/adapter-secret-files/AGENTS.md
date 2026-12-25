# adapter-secret-files

責務: 利用者がエージェントに渡す、鍵やパスワードなどの値を、利用者だけが読めるファイルに、1 日だけ置く。

- 値を、名前・エラー・ログに入れない。エージェントに渡すのは、ファイルの場所だけ（`app-core` の `secrets.rs`）。
- 会話の記録に値が残らないように伏せるのは、`chat` の `hidden.rs`。

試し方: `cargo test -p adapter-secret-files`
