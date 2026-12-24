# タスクごとにターミナルを分ける macOS アプリ

プロジェクト（フォルダ）とタスクごとに、ターミナルのタブと分割を分けて持つアプリです。いくつもの作業を並べて進めても、混ざりません。

- タスクを切り替えると、タブと分割の並びが、そのまま入れ替わる
- タスクごとに、専用の git の worktree とブランチを作れる（プロジェクトの隣の `<名前>.worktrees/` に置き、タスクと一緒に片付ける）。`.env` などは、リポジトリの `.worktreeinclude` に書くと写る
- アプリを閉じても、更新しても、中のコマンドは動き続ける
- Claude Code などが作業中か、確認を待っているかを、タブとサイドバーに出し、通知する。タブの名前は会話の題になる（`/rename` で付けた名前も）
- 同じことを、付属のコマンドからもできる（スクリプトやエージェントから操作できる）
- worktree を作ったときと消す前に、`pnpm install` などのコマンドを動かせる（組み込みのプラグイン「worktree のセットアップ」）。プロジェクトごとの設定か、リポジトリの `.worktreesetup` と `.worktreecleanup` に書く。リポジトリのものは、中身を見て許可するまで動かない
- プラグインで、コマンド・設定・テーマと、タスクを作ったとき・作業が終わったときなどの処理を足せる（[作り方](plugins/README.md)）
- 日本語と英語で使える（初めは macOS の言語に合わせる）

開発の途中です。ビルドしたものは、まだ配っていません。

## 作り方

要るもの: macOS 14 以降、[mise](https://mise.jdx.dev)、Xcode Command Line Tools（`xcode-select --install`）、空き容量 10 GB ほど。Rust・Node.js・pnpm は、mise が入れます。

```sh
mise trust && mise install
mise run build
open target/release/bundle/macos
```

できた `.app` を「アプリケーション」に入れて開きます。初めは 10 分以上かかることがあります。

## 知っておくこと

- **終了しても、中のコマンドは動き続けます。** 全部止めるときは、アプリのメニューの「完全に終了…」を使います。
- 設定・一覧・記録（`log.txt`）は `~/Library/Application Support/<ID>/` にあります。`<ID>` は [brand.toml](brand.toml) の `identifier` です。全部消すときは、「完全に終了…」の後に、このフォルダを消します。

## 直すとき

[AGENTS.md](AGENTS.md) に検証のしかたと決まり、[ARCHITECTURE.md](ARCHITECTURE.md) に設計と理由があります。
