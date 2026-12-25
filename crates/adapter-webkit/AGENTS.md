# adapter-webkit

責務: `browser` の `Engine` を、macOS の WKWebView で実装する。

- `stage.rs`: ページの全部と、窓の中の置き方。画面のスレッドにだけある。頼みは `later` で、頼まれた順に行う。別の窓は `apart.rs`。
- `view.rs`: ページと、扉（ARCHITECTURE.md §1「アプリの中のブラウザー」）。
- `watcher.rs`: ページの移動。開いてよいかを決める。`asker.rs`: ページが頼むこと（新しいタブ、確認、ログイン、カメラ、ファイル）。`downloads.rs`: ダウンロード。
- `tools.rs`・`gesture.rs`: ページの中を読む・撮る、押す・打つ。`kit.js` は、ページから見えない世界で動く道具で、`ear.rs` が、そこから届くものを受ける。
- `settings.rs`: 新しいページの設定（Cookie などの置き場所、名乗り方）。`private.rs`: Apple の文書に無い口。
- **ページに、アプリを呼ぶ口を足さない。** `WKScriptMessageHandler` は、ページからは見えない世界（`WKContentWorld`）だけに付ける。
- WebKit から渡された答えの口（completion handler）は、必ず 1 回だけ呼ぶ。呼ばずに捨てると、WebKit がアプリごと落とす。
- ページの問いには番号（`Asking::turn`）を付け、その番号への答えだけを渡す。答える間に、別のことを聞いてくることがある。
- **CLI からの操作（`gesture.rs`）で、利用者の画面に何も出さない。** ファイルを選ぶ画面、右クリックのメニュー、`<select>` の一覧、日付や色を選ぶ画面は、見せていないページのものでも、使っている窓に出る。全画面も、キーボードごと前に出る。しばらく後から頼むページもあるので、CLI が動かしてから 6 秒は、利用者が触るまで断る（`PageView::is_led`）。
- WebKit から呼ばれている間に `stage` を借りない（同じものを 2 回借りて落ちる）。`later` で後に回す。
- Apple の文書に無い口は、あることを確かめてから呼び、無くても動くようにする。

試し方: `cargo test -p adapter-webkit`。`tests/pages/` は、本物の WebKit で、小さなサイトのページを動かす（窓は出さない）。見え方とキーは、.app で見る（`mise run verify start`）。
