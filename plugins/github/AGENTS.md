# github

責務: 今いるブランチのコミットから PR の作成までと、GitHub の PR・Issue・CI。GitHub とのやり取りは、利用者が入れてログインした `gh` に頼む。

- **コミット・プッシュと、GitHub に書き込むのは `write.pl` だけ。** `page_only` なので、ページで押したときにだけ動く。足すときは、何がどこに書かれるかをページに出してから呼ぶ。ほかのファイルに書き込みがあると、試験が落ちる。
- アカウントは `gh` の設定フォルダ（`GH_CONFIG_DIR`）で分ける。一覧と操作は `account.pl`。形と操作は、Claude Code のプラグインとそろえる。
- トークンは読まない・聞かない・保存しない。`github.com` のほかには、`gh` でログインしてあるホストにだけ送る（環境変数の企業向けのトークンが、無関係のホストに渡るため）。
- 本文は、知らない人が書いたもの。`page/markup.js` が、許した要素だけを作り直す。`innerHTML` と `dangerouslySetInnerHTML` は使わない。
- 本文の画像と動画の URL は、聞くたびに変わる（`?` より後の、期限の付いた鍵）。読み直すたびに別のものとして扱うと、画面が壊れる。
- PR の下書きは、利用者が書いているもの（`draft-…`）と、エージェントが `github draft` で渡したもの（`handed-…`）を分けて覚える。どちらを使うかは、利用者が選ぶ。
- 一覧では、マージできるか（`part-merging.graphql`）を聞かない。GitHub が答えを作るのに 10 秒かかり、502 を返すこともある。
- 聞くのは、見えている間だけ（`page/base.js` の `useLoad`）。上限に当たったら、戻る時刻まで聞かない（`common.pl` の `api`）。
- `load.pl` は、GitHub の返事を読まずに、そのままページへ渡す（Perl の JSON は遅い）。何を出すかは、ページの `pull.js` などの、画面の部品を使わない関数で決める。
- 検索は `ISSUE_ADVANCED`。いくつものリポジトリは `(repo:a OR repo:b)` と囲む。空白で並べると、0 件になる。
- タスクに紐付けた Issue は、データのフォルダの `links.json`（`common.pl` の `links`）に、タスクの番号ごとに覚える。GitHub には何も書かない。
- 文は `texts.json`（日本語と英語）。
- `page/vendor/` は、[Preact](https://preactjs.com) 11.3.0（MIT）と [htm](https://github.com/developit/htm) 3.1.1（Apache-2.0）の配布物。直したのは、`hooks.js` の読み込み先と、ソースマップの行だけ。

やらないこと: コミットとプッシュのほかの git の操作（標準の「ソース管理」）。コミットするものの決まりも、そちらに合わせる。

試し方: `mise run check:ui:plugins`（決まった返事をする偽の `gh` で動かす。外には何も送らない）。画面の動きは、通しの試験の「GitHub の…」。
