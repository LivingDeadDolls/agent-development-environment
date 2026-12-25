# ここで作業するエージェントへ

設計と理由は [ARCHITECTURE.md](ARCHITECTURE.md)。触る crate・フォルダの AGENTS.md も読む。

## 検証

```sh
mise run check   # すべての検証。push の前に通す（CI は規約だけを見る）。落ちたら、出た文に直し方が書いてある
mise run gen     # brand.toml か messages/ja.ftl を変えたら
mise run start   # アプリを起動する（開発用。一覧は .app とは別に持つ）
mise run build   # .app を作る（target/release/bundle/macos/）
mise run dist 1.2.3   # 配るもの（.dmg と更新用のファイル）を作る。配り方は RELEASE.md
mise run shots   # 直す前後の見た目を撮って比べる（Google Chrome が要る）
mise run e2e     # 各機能を、画面と CLI から一通り操作して確かめる（3 分ほど。初めては、試験用のアプリのビルドの時間も足される。cua-driver が要る）
mise run verify start   # 本物とは別のデータで .app を起動する
```

画面・ターミナル・データの保存を変えたら、`mise run check` に加えて実機でも確かめる。
やり方と間違えやすい所は [.claude/skills/verify-app/SKILL.md](.claude/skills/verify-app/SKILL.md)。

## 決まり

- core に機能を足す前に、ARCHITECTURE.md §3 の「標準かプラグインか」で決める。決めたら、そこの表にも足す。
- 責務の crate は互いに依存しない。つなぐのは port か出来事で、組み立てるのは `app-core` だけ。
- 人に見せる文章をコードに書かない。`messages/` の `ja.ftl` と `en.ftl` に足して `mise run gen` し、Rust は `phrases::名前()`、画面は `t('キー')`。
- 製品名を書いてよいのは `brand.toml` だけ。
- エージェントの名前で分岐しない。
- 検査を黙らせない。規則が合わないなら、ARCHITECTURE.md と検査を一緒に直す。
- 公開する前提で書く。実在のパス・アカウント名・メールアドレスを入れない。

## main への入れ方

いくつもの作業が並んで `main` に push する。作業ごとに worktree とブランチを分け、`main` の作業ツリーでは直さない。

1. `git fetch` して `origin/main` を取り込む。ぶつかったら、後から push するほうが、両方の変更を残して解消する。
2. `mise run check` を通す。画面・ターミナル・データの保存を変えたら、変えた所に関係する通しの試験も通す（`E2E_ONLY='試験の名前の一部|別の一部' mise run e2e`。全部を通すのは、まとめて 1 回と、配る前。同時に動かしても、自動で順番を待つ。外側を `lockf` で包まない。自分を待って止まる）。
3. `git push origin HEAD:main`。先を越されていたら 1 から。

マージは普通のマージだけ（squash と rebase は使わない）。`main` の強制 push はできない。リポジトリは公開なので、push したものは誰でも見られる。

触る場所は ARCHITECTURE.md §5 の表にある。
