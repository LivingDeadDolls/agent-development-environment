# adapter-config-fs

責務: `config` の `ConfigFile` を、ファイルで実装する。

- 書いている途中で落ちても、前の中身が残るようにする（別の名前で書いてから、入れ替える）。
- リンクなら、リンクを残して、指す先を書き換える（設定をほかの場所で管理している人がいる）。

試し方: `cargo test -p adapter-config-fs`
