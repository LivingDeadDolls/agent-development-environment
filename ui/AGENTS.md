# ui

責務: 表示と入力。判断は core に置く。

- 依存の向きは `.dependency-cruiser.cjs`。
- `domain`: 型と純粋関数。`ports`: interface。`adapters`: その実装。`app`: 組み立てと状態。`features`: 画面。
- タスクごとのものなど、画面を開いたときに初めて作る状態（`app/` のクラス）は、`app/lasting.svelte.ts` の `lasting` で包んで作る。Svelte の `$derived` は、作ったときの部品が消えると変わらなくなるので、包まないと、画面を開き直したときに止まる。
- 文章は `t('キー')`。`t` は `getTranslate()` で受け取る。キーと差し込む値は型で確かめられる。描く所の外で引くなら、`$derived` で包む（開いたまま言語を変えられるように）。
- 項目名・選択肢・説明の書き方は、一番上の [AGENTS.md](../AGENTS.md) の「文言の書き方」。選択肢は短い名詞にする（「共有する」ではなく「共通」）。
- 処理中・読み込み中の表示は `components/Spinner.svelte`（ボタンなら `busy`）。ほかの印を作らない。
- 外から届いたキーは型で確かめられないので、`Format` の形で引く。
- 見た目の値は `src/app.css` の変数を使う。ボタン・入力欄・選ぶ欄・検索欄・ダイアログ・メニュー（ボタンは Menu、右クリックは ContextMenu）は `components/` の部品を使い、足りなければ部品に足す（画面ごとに作らない）。アイコンは `components/icons.ts` の表に足し、名前で使う。乗せたときの説明は、要素に `data-tooltip` を付ける。
- WebKit が最初から持つ Web ページの動き（右クリックメニュー、画面の文字の選択、入力の自動修正）は止めてある（`App.svelte`・`app.css`・`components/` の入力欄）。頼まれていない動きが出ていないか、実機でも見る。
- 打って 1 つを選ぶ画面は `components/PickDialog.svelte`、打った文字から探すのは `domain/search.ts` を使う（画面ごとに探し方を変えない）。
- 確認は `components/Dialog.svelte` で作る。`confirm()` と `alert()` は使わない（Tauri の dialog プラグインが置き換えていて、何も出さずに必ず「はい」になる）。
- `scripts/` は画面・文言の表・文字列の検査。文字列の規則は Rust のコードにも効く。足したら `checks.test.mjs` に違反の例も足す。

試し方: `mise run check:ui`
