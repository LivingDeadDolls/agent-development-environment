# adapter-macos

責務: macOS に頼むこと。`open` の `System` を、`/usr/bin/open` とファイルの属性で実装する。

- 実行されうるものの見分けは `kind`。迷うものは、開かないほう（`Script`・`Program`）に入れる。

試し方: `cargo test -p adapter-macos`
