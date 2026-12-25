# adapter-macos

責務: macOS に頼むこと。`open` の `System` を、`/usr/bin/open` とファイルの属性で実装する。利用者の言語と、日本語の読みも、ここで聞く。

- `notice.rs` は macOS の通知。`.app` の全体に署名が無いと、macOS が断る（`UNErrorDomain Code=1`）。
- `keychain.rs` は、鍵やパスワードの置き場所。試験は、ホームを分けた自分のキーチェーンで行う（本物に触らない）。
- 実行されうるものの見分けは `kind`。迷うものは、開かないほう（`Script`・`Program`）に入れる。

試し方: `cargo test -p adapter-macos`
