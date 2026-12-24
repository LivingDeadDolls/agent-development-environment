# adapter-webkit

責務: `browser` の `Engine` を、macOS の WKWebView で実装する。

- `stage.rs`: ページの全部と、窓の中の置き方。画面のスレッドにだけある。頼みは `later` で、頼まれた順に行う。
- `view.rs`: ページと、扉（ARCHITECTURE.md §1「アプリの中のブラウザー」）。
- `watcher.rs`: ページから届くもの。開いてよいかを決める。
- **ページに、アプリを呼ぶ口を足さない。** `WKScriptMessageHandler` を足すなら、ページからは見えない世界（`WKContentWorld`）だけにする。
- WebKit から呼ばれている間に `stage` を借りない（同じものを 2 回借りて落ちる）。`later` で後に回す。
- Apple の文書に無い口は、無くても動くようにする。

試し方: 型と URL の見分けは `cargo test -p adapter-webkit`。描くこととキーは、.app で見る（`mise run verify start`）。
