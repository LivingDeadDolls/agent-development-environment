# ここで作業するエージェントへ

設計と理由は [ARCHITECTURE.md](ARCHITECTURE.md)。触る crate・フォルダの AGENTS.md も読む。

## 検証

```sh
mise run check   # すべての検証。CI も同じもの。落ちたら、出た文に直し方が書いてある
mise run gen     # brand.toml か messages/ja.ftl を変えたら
mise run start   # アプリを起動する（開発用。一覧は .app とは別に持つ）
mise run build   # .app を作る（target/release/bundle/macos/）
```

## 決まり

- core に機能を足す前に、プラグインで作れないかを先に考える。
- 責務の crate は互いに依存しない。つなぐのは port か出来事で、組み立てるのは `app-core` だけ。
- 人に見せる文章をコードに書かない。`messages/ja.ftl` に足して `mise run gen` し、Rust は `phrases::名前()`、画面は `t('キー')`。
- 製品名を書いてよいのは `brand.toml` だけ。
- エージェントの名前で分岐しない。
- 検査を黙らせない。規則が合わないなら、ARCHITECTURE.md と検査を一緒に直す。
- 公開する前提で書く。実在のパス・アカウント名・メールアドレスを入れない。

触る場所は ARCHITECTURE.md §5 の表にある。
