# 設計書

最小の core ＋ プラグイン。目的は、**エージェントが 1 つの変更をするとき、読む範囲と壊しうる範囲を 1 か所に閉じ込めること**。
規則は、できる限り「守ってください」ではなく「破ると CI が落ちる」にする（§6）。

製品名はこの文書にもコードにも書かない（`brand.toml` だけが知っている）。

## 1. 層

依存は下から上への一方向だけ。

```
kernel                 ID・エラー・出来事の型だけ。ロジックなし
  ↑
責務（I/O なし。互いに依存しない。自分に要る port を trait で持つ）
  task                 プロジェクトとタスクの一覧・並び・作業場所
  terminal             ターミナルのセッション
  agent                起動の計画・セッションの状態・承認の答えの合成
  open                 ファイルを開く先の選び方
  config               設定の合成・検証・JSON Schema
  command              コマンドの登録と実行
  message              文言の引き方（言語・上書き・予備の順）
  plugin               plugin.toml の検証・有効化・起動と停止の状態
  ↑
adapter（責務の port を実装する。外の世界と話すのはここだけ）
  adapter-sqlite  adapter-pty  adapter-config-fs  adapter-macos  adapter-log-file
  adapter-project-image    一覧に出す画像を、プロジェクトのフォルダの中から探す
  adapter-terminal-host    terminal を、アプリとは別のプロセス（端末ホスト）で動かす
  adapter-claude       Claude Code CLI（組み込みのエージェント）
  adapter-plugin-process   プラグインのプロセスとの標準入出力
  ↑
core（crate は app-core） 組み立てと、出来事の配り先の対応表。ロジックなし
  slots/               差し込み口 1 つにつき 1 ファイル。責務の port を「プラグインのコマンドを呼ぶ」形で実装する
  ↑
protocol               外との約束（JSON-RPC の型）。kernel の型は使わず、自分の型を持つ
  ↑
desktop（Tauri） / cli
```

- **責務の crate はプラグインの存在を知らない。** `task` が知っているのは `WorkspaceProvider` という port だけで、中身がフォルダそのものか、worktree のプラグインかは知らない。つなぐのは `app-core/src/slots/` だけ。
- **protocol は kernel の型を外に出さない。** core の中で自分の型に詰め替える。内部を作り直してもプラグインは壊れない。
- `protocol` に依存してよいのは core・desktop・cli・adapter-plugin-process だけ。
- 依存の向きの元は `crates/checks/boundaries.toml`。上の図は全体像で、まだ無い crate も含む。
- crate は、中身ができるときに作る。空の crate は置かない。port は「I/O」か「実装を実際に差し替えるもの」にだけ作る。

### 端末ホスト

シェルと直前の出力は、アプリではなく端末ホスト（裏のプロセス）が持つ。アプリを終えても、更新しても、落ちても、中の作業は続く。

```
アプリ（app-core の Client） ⇄ Unix ソケット（<データの置き場所>/terminals/） ⇄ 端末ホスト（Terminals ＋ adapter-pty）
```

- 実行ファイルはアプリと同じもの（引数で分かれる）。写してから launchd に起動してもらう。使われなくなったら自分で終わる。
- 前の版のホストが動いたまま、新しい版のアプリが開かれることがある。通信の形が違うときは、勝手に止めず、利用者に選んでもらう。
- 同じデータを開けるアプリは 1 つだけ（`adapter-sqlite` がロックを持つ）。2 つ目は一覧を開けず、案内だけを出す。
- 気をつけることは `crates/adapter-terminal-host/AGENTS.md`。

### 画面（ui/src）

```
domain/      型と純粋関数
ports/       interface
adapters/    ports の実装（@tauri-apps を使ってよいのは adapters/tauri だけ）
app/         組み立てと状態
features/    画面。互いに import しない
components/  見た目だけの部品
```

判断は core に置き、画面は表示と入力だけを受け持つ。**同じ規則を Rust と TS の両方に実装しない。** 例外は文言を引く処理だけ（描画のたびに同期で要るため）。期待値の `crates/message/tests/cases.json` を両方のテストで共有する。

## 2. SOLID をここでの規則に直したもの

| 原則 | ここでの規則 |
|---|---|
| S 単一責任 | 1 crate・1 ファイルに 1 つの責務。ファイルが 400 行を超えたら、責務が混ざっていないか見直す |
| O 開放閉鎖 | エージェント・タブの種類・作業場所・開く先を足すとき、core と責務の crate を編集しない。エージェントの名前で分岐しない |
| L 置換 | 1 つの port に 1 つの契約テスト。本物・偽物・プラグイン経由の全実装が同じテストを通る |
| I 分離 | port と差し込み口は用途ごとに分ける。プラグインは使う口だけを宣言する。「何でもできる host」を渡さない |
| D 依存逆転 | port は使う側の crate に置く。実装を知ってよいのは core（画面は `app/composition.ts`）だけ |

## 3. プラグイン

置き場所は `<データの置き場所>/plugins/<id>/plugin.toml`。設定の `plugins.enabled` に書いたら信頼する（権限の仕組みは作らない）。並びが適用順になる。

```toml
id = "accounts"              # 英小文字・数字・ハイフン
api = 0                      # 0 の間は互換を約束しない
process = ["./accounts"]     # 無ければ、宣言とページだけのプラグイン
# start = "always"           # 定期実行など、常駐が要るときだけ
events = ["agent.state"]
settings = "settings.schema.json"   # 値は設定の [plugins.accounts]
messages = "messages"        # messages/ja.ftl など

[[commands]]
id = "accounts.prepare"

[[launch]]
agents = ["claude"]
command = "accounts.prepare"
```

### 差し込み口

どの口も「宣言 ＋ core が呼ぶコマンドの ID」。

| 口 | 実装する port | 渡す → 返す | 複数あるとき | 失敗・時間切れ |
|---|---|---|---|---|
| `[[commands]]` | command の Handler | 引数 → JSON | ID は重ならない | エラーを返す |
| `[[agents]]` | agent の `AgentAdapter` | 計画 → `{argv, env}` | id は重ならない | 起動しない |
| `[[launch]]` | agent の `LaunchStep` | 計画 → 直した計画 | 順に重ねる | 起動しない（5 秒） |
| `[[permission]]` | agent の `PermissionDecider` | ツール・入力 → allow / deny / ask | deny > ask > allow | ask（2 秒） |
| `[workspace]` | task の `WorkspaceProvider` | プロジェクト・タスク → パス | 設定で 1 つ選ぶ | タスクを作らない・消さない（時間制限なし。中止できる） |
| `[[openers]]` | open の `FileOpener` | パス・行 → なし | glob に最初に合ったもの | エラーを表示する |
| `[[views]]` place = "tab" | 画面の `TabKind` | HTML のページ | id は重ならない | タブの中にエラー |
| `[[views]]` place = "sidebar" | 画面の `SidebarSection` | なし → 行のデータ | 順に並べる | 区画の中にエラー |
| `events` | 出来事の受け手 | 一方通行 | 全員に配る | 捨てる（再送しない） |

秒数は最初の値で、実際に使って直す。

後から足す口（決定済み。最初は作らない）: 重ねて出す画面、キーの表、macOS の通知、テーマ。

アイコンは、名前と線の座標（`<path>` の d）の表で持つ（`ui/src/components/icons.ts`）。プラグインの宣言にアイコンの欄を足すのは最初のプラグインを作るとき、セットの差し替えはテーマを作るとき。どちらも SVG や HTML は受け取らず、同じ形の表を重ねる。

### エージェントの起動

```
計画 {task, agent, cwd, prompt, model, effort, mode, resume, mcp, env}
  → LaunchStep を順に（どのエージェントかを知らなくてよい言葉で直す）
  → AgentAdapter が argv と env にする（CLI ごとの引数を知るのはここだけ）
  → core が 1 か所で引用符を付けてターミナルへ
```

- 新規・再開・分岐・復元のすべてが、必ずこの道を通る。
- エージェントの id はただの文字列。組み込みの Claude も `AgentAdapter` の 1 つでしかない。
- 状態はターミナルではなくエージェントのセッションに持たせる（`agent.report` → `agent.state`）。

### 通信

- JSON-RPC 2.0。プロセスは標準入出力に 1 行 1 件、ページは postMessage。CLI も同じ形。
- 版は最初の `initialize` で 1 回だけ確かめる。同じ版の中では足すだけ（知らない項目は無視する）。
- 型の元は `protocol` crate。JSON Schema を書き出し、TS の型を生成する。手で 2 か所に書かない。
- 落ちたら次に必要なときに起動し直す。1 分に 3 回落ちたら止めて知らせる。
- 終了するときは `app.quitting` を送り、最大 2 秒待つ。

### ページ

- `plugin://<id>/` から配り、`sandbox="allow-scripts allow-same-origin"` の iframe に入れる。Tauri の API にも親の画面にも触れない（実機で確認済み）。
- **`plugin://` と本体のオリジンは必ず別にする。** 同じにすると、この sandbox の指定では iframe が親に触れる。
- 色は CSS 変数、言語と文言の表は core が渡す。
- 映像など重いデータは、ページから自分のプロセスの localhost へ直接つなぐ。

### 同梱のプラグイン

同じリポジトリの `plugins/<id>/` に置く。**使ってよいのは公開の API だけ**（core の crate にも ui/src にも依存しない）。API を直すときは同じコミットでプラグインも直す。

## 4. i18n

形式は **Fluent（.ftl）**。理由: 複数形などの言語の規則を文章側に書ける。製品名を入れる仕組み（term）が形式にある。Rust（fluent-bundle 0.16）と JS（@fluent/bundle 0.19）で、同じ表が同じ結果になることを確認した。

```
# brand.ftl（brand.toml から生成）
-app = …
# messages/ja.ftl
task-delete-confirm = { $title } を削除しますか？
```

- **コードに文章を書かない。** 書くのはキーと値だけ。画面は `t('キー', { 値 })`、Rust は表から生成した関数 `phrases::名前(値)`。無いキーと足りない値は、どちらもコンパイル・型の検査で落ちる。画面・CLI・エラー・設定の項目名・メニュー・aria-label・通知のすべてが対象。
- **境界を越えるのも文章ではなくキー。** 責務の crate のエラーは自分の enum で返し、`app-core/src/errors.rs` が `{key, args}` の文にする。画面と CLI にはこの形で届く。`text` で渡してよいのは、タスク名やファイル名など利用者のデータだけ。
- **表示名のキーは ID から決まる。** 宣言に表示名の欄を作らない。`accounts.prepare` コマンド → `accounts-command-prepare`。Fluent のキーに `.` は使えない（JS 版は黙って捨てる）ので、区切りは `-`。
- 1 つの文に 1 つのキー。Fluent で使うのは、値の差し込み・複数形などの分岐・term だけ。次は検査で落とす:
  - 属性（`.title =`）: 上書きすると消える。
  - 1 語だけのキー（`save` など）: ほかの用途の文字列と見分けられず、使っていないことが分からない。
  - term の中の値（`-名前 = { $x }`）: 渡らない。
  - 文からほかの文への参照: 参照先に要る値が、使う側から見えない。使い回す言葉は term（`-名前`）にする。
  - 関数（`NUMBER()` など）: Rust 側に無い。
  - 同じ名前の文と term: Rust の Fluent では、後のものが前のものを消す。
- 引く順: 利用者の上書き → 選んだ言語 → 日本語。キーが無い・値が足りないなど**エラーが出たら次へ進む**。最後まで無ければキーをそのまま出す。
- 文を部品でつなげて作らない（語順が言語で違う）。日付と並び順は `Intl` に任せる。数は整数だけを差し込む（小数は、複数形の選び方と書式が Rust と画面でそろわない）。桁区切りは今は付けない。
- macOS のメニューも表から作る（Tauri の既定のメニューは英語の固定）。
- 双方向テキスト用の見えない制御文字は切る（`useIsolating: false`。入れるとコピーやターミナルの表示が崩れる）。右から左の言語を足すときに見直す。
- ログは英語固定で、翻訳しない（検索できるようにするため）。画面には出さない。Rust は `log::error!`、画面は投げるか `reportError()`。どちらも `<データの置き場所>/log.txt` に残る。ターミナルの入出力と、利用者が入力したものは書かない。

## 5. エージェントが保守しやすくするための決まり

- **検証のコマンドは 1 つ。** `mise run check` が §6 のすべてを行う。CI も同じものを呼ぶ。
- **検査のエラーは、直し方まで書く。** 例: 「`task` → `terminal` の依存は禁止。出来事か port でつなぐ（ARCHITECTURE.md §1）」。
- **情報は 1 か所。** 依存の向きは `boundaries.toml` だけ、コマンドの一覧と型は生成物だけ。AGENTS.md に写さない。
- crate とプラグインごとの AGENTS.md は 30 行まで。書くのは「責務」「ここでやらないこと」「試し方」だけ。
- 生成したファイルは先頭に生成元を書き、手で直さない。
- 実行時の流れは `app-core/src/routes.rs` の対応表 1 つで追える。出来事の受け手をほかの場所で登録しない。
- 失敗を握りつぶさない。`unwrap` はテストと起動時の組み立てだけ。
- よくある変更は、触る場所を決めておく:

| 変更 | 触る場所 |
|---|---|
| エージェントを足す | `plugins/<id>/` だけ |
| 差し込み口を足す | 責務の port ＋ 契約テスト → `protocol` → `app-core/src/slots/<口>.rs` → `plugin` の宣言の型 |
| コマンドを足す | その責務の crate ＋ 文言の表 |
| 言語を足す | `messages/<言語>.ftl` ＋ `app-core` の表の一覧 ＋ `apps/desktop/Info.plist`（macOS が足すメニューの言語） |
| 製品名を変える | `brand.toml` だけ |

## 6. CI で落とすもの

動いているもの（`mise run check`）:

| 規則 | 検査 |
|---|---|
| crate の依存の向き | `boundaries.toml` と `cargo metadata` の突き合わせ（optional な依存も見る） |
| 画面の依存の向き・循環 | 層ごとに使ってよい層の表（`.dependency-cruiser.cjs`）。`.svelte` の型だけの import も見る。`import.meta.glob` は禁止 |
| 製品名の直書きがない | `brand.toml` の値が、生成物以外のファイルにあれば落とす |
| 文章の直書きがない（コード） | Rust・TS・Svelte の文字列に日本語があれば落とす。Rust は `#[error("…")]` などの属性も見る |
| 文章の直書きがない（画面・ページ） | 画面に出るテキスト・式と `title`・`aria-label`・`placeholder`・`alt` に、文字の直書きがあれば落とす（英語も見つかる。変数を通した英語は見つからない） |
| 文言の表が壊れていない | 構文エラー、§4 で使わないと決めた書き方、使っていないキー、言語ごとの違い |
| i18n の漏れ | 文言に印を付けて画面を描き、印の無い文字があれば落とす。画面や状態を足したら、このテストに描く場面を足す |
| 生成物が最新 | 生成し直した結果と比べる |
| 画面と Rust の呼び出しが同じ | `invoke('名前', { 引数 })` と `#[command]` の関数の、名前と引数の名前を突き合わせる。両側にあるデータの形は、項目の名前を突き合わせる（表は `ui/scripts/commands.mjs`） |
| 見た目がそろっている | 画面の CSS に、変数でない色・文字の大きさ・角丸があれば落とす。`<dialog>`・`<input>`・`<svg>` は `components/` の中だけ |

対象ができたときに入れるもの:

| 規則 | 検査 | いつ |
|---|---|---|
| エージェント名での分岐がない | `adapter-claude` と `plugins/` 以外の文字列に `claude` などがあれば落とす | エージェントの起動（§7 の 3） |
| 契約テストの漏れ | port の実装の一覧と、契約テストを呼んでいる一覧の突き合わせ | 1 つの port に 2 つ目の実装ができたとき |
| プラグインが公開の API だけを使う | 依存の検査に `plugins/` を足す | 最初のプラグイン（§7 の 4） |
| 文言が Rust と画面で同じ | 下の注 | 2 つ目の言語か、利用者の上書きを入れるとき |
| プラグインの文言のキーの接頭辞 | 文言の検査に `plugins/*/messages/` を足す | 同上 |
| protocol の互換 | 固定した JSON の例が読めなくなったら落とす | `api = 1` にするとき |

注（文言が Rust と画面で同じ）: 今は日本語の表だけなので、次の違いは起きない。2 つ目の言語か上書きを入れるときに、先に解決する。
- 言語の書き方の別名（`iw`・`en-UK` など）の採否が、Rust と `Intl` で違う。
- 複数形の選び方が、言語と件数によって違う（ルーマニア語の 101 など。`fluent-bundle` の規則のデータが古い）。
- 構文の壊れた文の読み方が違う。

直し方の案: どの表のどの文を使うかを Rust が 1 回だけ決め、画面には決まった文だけを渡す。複数形は、足す言語ごとに `cases.json` で境目を確かめる。

検査は、よくある書き方で起きる違反だけを見る。まれな書き方の見逃しは、実際に困ってから足す。邪魔になった検査は消す。

機械では見られず、レビューで見るもの: 責務の分け方が妥当か、port が大きすぎないか、文章を部品でつないでいないか、Rust の中と、変数を通した英語の直書き。

## 7. 作る順番

形が正しいかを、早い段階で本物のプラグインで確かめる。

1. 骨組みと §6 の検査（中身が無いうちに入れる）、`message`、`brand.toml`（済み）
2. `task`・`terminal`・タブと分割
   - 済み: フォルダを足す → タスクを作る → そのフォルダでターミナルが 1 つ開く
   - 済み: プロジェクトとタスクの削除、タスクの名前の変更（消したタスクのターミナルを止める。最初の出来事と `routes.rs`）
   - 済み: 端末ホスト（アプリを終えても、更新しても、シェルが動き続ける）
   - 次: タブと分割（⌘W は「タブを閉じる」にする。それまで ⌘W は置かない）
3. `agent` と `adapter-claude`
4. `plugin` と複数アカウントのプラグイン（`[[launch]]`）。**core を 1 行も直さずに作れたら合格**
5. worktree のプラグイン（`[workspace]`）と Diff のプラグイン（タブのページ）
6. Codex のプラグイン（`[[agents]]`）。3 で Claude に寄った設計になっていないかが、ここで分かる
7. CLI と自動更新（正式な署名で、更新の後もホストがフォルダを読めるかを確かめる。`.app` は一度に入れ替える）

## 8. 確かめていないこと

- iframe が増えたときのメモリ（目標は全体で 150MB 以下）と、iframe の中のキー入力を本体に渡す方法 → 5 で測る
- リリースビルドでの iframe の隔離（確かめたのは dev ビルド、Tauri 2.13.1）→ 5 で確かめる
- fluent-rs と @fluent/bundle は、最後の版が 2025 年。使う機能は形式の基本だけに留め、`message` の外に型を出さない（乗り換えられるように）
