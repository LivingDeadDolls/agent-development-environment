# github

責務: GitHub の PR・Issue・CI を見て、操作する。GitHub とのやり取りは、利用者が入れてサインインした `gh` に頼む。

- **書き込むのは `write.pl` だけ。** `page_only` なので、ページで押したときにだけ動く。足すときは、何がどこに書かれるかをページに出してから呼ぶ。ほかのファイルに書き込みがあると、試験が落ちる。
- トークンは読まない・聞かない・保存しない。`github.com` のほかには、`gh` でサインインしてあるホストにだけ送る（環境変数の企業向けのトークンが、無関係のホストに渡るため）。
- 本文は、知らない人が書いたもの。`page/markup.js` が、許した要素だけを作り直す。`innerHTML` と `dangerouslySetInnerHTML` は使わない。
- 本文の画像と動画の URL は、聞くたびに変わる（`?` より後の、期限の付いた鍵）。読み直すたびに別のものとして扱うと、画面が壊れる。
- PR の下書きは、利用者が書いているもの（`draft-…`）と、エージェントが `github draft` で渡したもの（`handed-…`）を分けて覚える。どちらを使うかは、利用者が選ぶ。
- 一覧では、マージできるか（`part-merging.graphql`）を聞かない。GitHub が答えを作るのに 10 秒かかり、502 を返すこともある。
- 聞くのは、見えている間だけ（`page/base.js` の `useLoad`）。上限に当たったら、戻る時刻まで聞かない（`common.pl` の `api`）。
- `load.pl` は、GitHub の返事を読まずに、そのままページへ渡す（Perl の JSON は遅い）。何を出すかは、ページの `pull.js` などの、画面の部品を使わない関数で決める。
- 検索は `ISSUE_ADVANCED`。いくつものリポジトリは `(repo:a OR repo:b)` と囲む。空白で並べると、0 件になる。
- 文は `texts.json`（日本語と英語）。
- `page/vendor/` は、[Preact](https://preactjs.com) 11.3.0（MIT）と [htm](https://github.com/developit/htm) 3.1.1（Apache-2.0）の配布物。直したのは、`hooks.js` の読み込み先と、ソースマップの行だけ。

やらないこと: git の操作（標準の「ソース管理」）。例外は、PR を作るときのプッシュだけ。

試し方: `node --test 'scripts/plugins/github/*.test.mjs'`（偽の `gh`。外には何も送らない）。画面の動きは `scripts/e2e/e2e.test.mjs` の「GitHub の…」。
