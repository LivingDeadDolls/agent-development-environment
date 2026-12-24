# message

責務: 文言の表を引いて文章にする。どの言語の表を使うかは、`app-core` が決める。

やらないこと:
- ファイルを読まない。表の中身は呼ぶ側が渡す。
- Fluent の型を外に出さない（ほかの形式に乗り換えられるように）。

画面側に同じ処理がある（`ui/src/domain/translate.ts`）。動きを変えるときは、両方と `tests/cases.json` を一緒に直す。

試し方: `cargo test -p message` と `pnpm -C ui test`
