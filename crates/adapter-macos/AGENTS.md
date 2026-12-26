# adapter-macos

責務: macOS に頼むこと。`open` の `System` を、`/usr/bin/open` とファイルの属性で実装する。利用者の言語と、日本語の読みも、ここで聞く。

- `notice.rs` は macOS の通知。`.app` の全体に署名が無いと、macOS が断る（`UNErrorDomain Code=1`）。
- `editors.rs` は、選べるエディターと、それぞれの開き方。シェルには渡さず、引数で渡す。
- 実行されうるものの見分けは `kind`。迷うものは、開かないほう（`Script`・`Program`）に入れる。

試し方: `cargo test -p adapter-macos`
