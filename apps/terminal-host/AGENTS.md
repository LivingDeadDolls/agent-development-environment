# terminal-host

責務: 端末ホスト（シェルを持つ裏のプロセス）の実行ファイル。中身は `crates/adapter-terminal-host`。

- アプリの実行ファイルとは別にし、それだけで署名する（理由は `src/main.rs`）。署名に付ける権限は `apps/desktop/entitlements.plist`、許可を尋ねる画面の文は `Info.plist`。
- `.app` に入れるのは `mise run build`（`apps/desktop/bundle.json`）。開発用の起動では使わない。

試し方: `mise run verify start`。権限が付いているかは `codesign -d --entitlements - <データの置き場所>/terminals/terminal-host` で見る。
