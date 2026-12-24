app-name = { -app }
command-name = { -command }

activity-bar-label = アクティビティバー
settings-open = 設定
settings-title = 設定
settings-pages = 設定の分類
settings-page-general = 一般
settings-page-appearance = 表示
settings-page-terminal = ターミナル
settings-page-editor = エディター
settings-page-shortcuts = ショートカット
settings-page-notifications = 通知
settings-page-plugins = プラグイン
settings-page-project = プロジェクト
settings-group-app = アプリ
settings-group-more = 拡張
settings-group-project = プロジェクト
settings-scope = 設定の対象
settings-scope-all = すべてのプロジェクト
settings-inherit-value = 全体と同じ（{ $value }）
settings-none = 指定なし
settings-on = オン
settings-off = オフ
settings-shortcuts-note = 変更する項目をクリックして、新しいキーの組み合わせを押します。
settings-shortcut-press = キーを押してください
settings-shortcut-none = 未設定
settings-shortcut-clear = 「{ $title }」のキーを外す
settings-shortcut-reset = 「{ $title }」を標準のキーに戻す
settings-shortcut-taken = { $keys } は「{ $title }」で使っています
settings-project-note = 「{ $project }」だけに使う設定です。ほかの項目は「すべてのプロジェクト」で変更します。
settings-section-language = 言語
settings-section-confirm = 確認
settings-section-file = 設定ファイル
settings-section-cli = コマンドライン
settings-section-update = アップデート
settings-section-plugins = インストール済み
settings-section-plugins-builtin = 組み込み
settings-section-plugin-settings = 設定
settings-section-plugin-commands = コマンド
settings-section-plugin-themes = テーマ
settings-section-start = 起動
settings-section-save = 保存
settings-section-text = 文字と表示
settings-section-files = ファイルの一覧
settings-section-keys = キー入力
settings-section-copy = コピーと貼り付け
settings-unit-px = px
settings-unit-percent = %
settings-unit-times = 倍
settings-unit-lines = 行
settings-unit-ms = ミリ秒
settings-language = 表示する言語
settings-language-detail = macOS の選択画面などは、開き直すと切り替わります。
settings-language-system = macOS に合わせる
settings-language-ja = 日本語
settings-language-en = English
settings-version = バージョン
settings-update-unavailable = 自分でビルドしたアプリでは、アップデートを確認できません。
settings-update-check = 確認
settings-update-auto = 自動で確認
settings-update-auto-detail = アプリを開いたときに、新しいバージョンがあるか確認します。
update-checking = 確認中…
update-latest = 最新のバージョンです。
update-found = バージョン { $version } を使えます。
update-open = アップデート…
update-title = バージョン { $version } にアップデートしますか？
update-detail = アプリを開き直します。動いているコマンドは続きますが、会話の作業は途中で止まります。何も動いていないときは、ターミナルの表示が消えることがあります。
update-submit = アップデート
update-downloading = ダウンロード中… { $percent }%
settings-confirm-close = 動いているタブを閉じる前に確認
settings-file = config.toml
settings-file-detail = 設定はこのファイルに保存しています。直接書き換えると、このアプリに戻ったときに反映されます。
settings-file-open = 開く
settings-cli = コマンドで操作
settings-cli-detail = このアプリのターミナルから、タブや設定を操作できます。
settings-cli-help = { -command } help
settings-project-name = 表示名
settings-project-icon = アイコン
settings-project-icon-none = 選択しない場合は、フォルダ内の画像か頭文字を表示します。
settings-project-icon-choose = 選択…
settings-project-icon-remove = 外す
settings-plugin-add = プラグインを追加
settings-plugin-add-detail = 信頼できるプラグインだけを、フォルダに入れてください。
settings-plugin-folder = フォルダを開く
settings-plugin-problem = plugin.toml に間違いがあります: { $problem }
settings-plugins-none = プロジェクトごとの設定がある、有効なプラグインはありません。「すべてのプロジェクト」で有効にできます。
settings-plugin-back = プラグインの一覧に戻る
settings-plugin-version = バージョン { $version }
settings-plugin-author = 作者: { $author }
settings-plugin-command = { -command } { $plugin } { $command }
settings-plugin-files = プラグインのファイル
settings-plugin-files-detail = コピーして「インストール済み」に入れると、変更できます。
settings-section-notice-what = 通知すること（Claude Code などの対応プログラムのみ）
settings-section-notice-how = 通知の方法
settings-notice-active = このアプリを使っているとき
settings-notice-inactive = ほかのアプリを使っているとき
settings-notice-in-app = アプリ内の通知
settings-notice-system = macOS の通知
settings-notice-both = 両方
settings-notice-off = なし
settings-notice-sound = 通知音
settings-notice-content = 内容を表示
settings-notice-content-detail = 何の確認を待っているかなどを、通知に出します。
settings-notice-badge = Dock のアイコンに件数を表示
settings-notice-allow = macOS の通知の許可
settings-notice-allow-open = システム設定を開く
settings-theme = テーマ
settings-theme-system = システムに合わせる
settings-theme-light = ライト
settings-theme-dark = ダーク
settings-theme-for-light = ライトのとき
settings-theme-for-dark = ダークのとき
settings-section-themes = カスタムテーマ
settings-section-background = 背景
settings-theme-custom = カスタム { $number }
settings-theme-create = テーマを作成
settings-theme-create-detail = 今のテーマをコピーして作ります。
settings-theme-create-submit = 作成
settings-theme-edit = 編集
settings-theme-edit-name = 「{ $theme }」を編集
settings-theme-back = 表示の設定に戻る
settings-theme-name = 名前
settings-theme-remove = テーマを削除
settings-theme-remove-submit = 削除
settings-theme-remove-title = 「{ $theme }」を削除しますか？
settings-theme-remove-detail = 使っている場合は、標準のテーマに戻ります。
settings-section-colors-app = 画面の色
settings-section-colors-terminal = ターミナルの色
settings-color-background = 背景
settings-color-panel = ターミナルとダイアログの背景
settings-color-raised = ボタンと選択中の行の背景
settings-color-text = 文字
settings-color-muted = 補足の文字
settings-color-line = 枠線
settings-color-accent = 強調
settings-color-on-accent = 強調の上の文字
settings-color-focus = 入力先の枠線
settings-color-blocked = 確認待ちの印
settings-color-done = 完了の印
settings-color-error = エラー
settings-color-match = 検索で見つかった所
settings-color-match-current = 検索で今いる所
settings-color-black = 黒
settings-color-red = 赤
settings-color-green = 緑
settings-color-yellow = 黄
settings-color-blue = 青
settings-color-magenta = マゼンタ
settings-color-cyan = シアン
settings-color-white = 白
settings-color-bright-black = 明るい黒
settings-color-bright-red = 明るい赤
settings-color-bright-green = 明るい緑
settings-color-bright-yellow = 明るい黄
settings-color-bright-blue = 明るい青
settings-color-bright-magenta = 明るいマゼンタ
settings-color-bright-cyan = 明るいシアン
settings-color-bright-white = 明るい白
settings-background = 背景画像
settings-background-none = PNG・JPEG・HEIC・WebP・GIF を使えます。
settings-background-choose = 選択…
settings-background-remove = 外す
settings-background-strength = 画像の濃さ
settings-transparency = ウィンドウの透過
settings-transparency-detail = 後ろの画面を、ぼかして透かします。
settings-zoom = 画面の拡大率
settings-zoom-detail = 文字やボタンを含めて、画面全体を拡大・縮小します。
settings-animation = アニメーション
settings-animation-detail = ボタンの色や矢印の向きを、なめらかに切り替えます。
settings-marks = 作業の印
settings-marks-dot = 点
settings-marks-symbol = 記号
settings-tab-names = タブに名前を表示
settings-tab-names-detail = オフにすると、アイコンだけになります。
settings-dim = 入力先でないタブを暗くする
settings-dim-detail = 分割して並べているとき、いま入力しているタブが見分けやすくなります。
settings-shell = シェル
settings-shell-detail = 次に開くターミナルから使います。空欄なら、Mac のログインシェルです。
settings-shell-default = 例: /bin/bash
settings-font = フォント
settings-font-detail = 空欄か、見つからないフォントなら Menlo で表示します。
settings-font-default = Menlo
settings-font-size = 文字の大きさ
settings-line-height = 行の高さ
settings-padding = 余白
settings-padding-detail = ターミナルの文字と枠の間をあける幅です。
settings-cursor = カーソルの形
settings-cursor-block = ブロック
settings-cursor-bar = 縦線
settings-cursor-underline = 下線
settings-cursor-blink = カーソルを点滅
settings-scrollback = さかのぼれる行数
settings-scrollback-detail = タブやタスクを切り替えた後と、アプリを開き直した後は、5000 行ほどまでです。
settings-autosave = 自動で保存
settings-autosave-detail = 入力が止まると、少し待ってから保存します。
settings-autosave-delay = 保存するまでの時間
settings-editor-font-detail = 空欄なら、ターミナルと同じです。
settings-wrap = 長い行を折り返す
settings-markdown = Markdown の表示
settings-whitespace = 空白とタブを記号で表示
settings-shift-enter = Shift+Enter で改行
settings-shift-enter-detail = Claude Code などの入力欄で、送信せずに改行します。オフにすると Enter と同じ動きになります。
settings-option = Option キーを Alt として使う
settings-option-detail = Option と文字のキーの組み合わせを、プログラムのショートカットに使います。オンの間は、Option で記号を入力できません。
settings-yen = ¥ キーで \ を入力
settings-yen-detail = 日本語配列のキーボードで、¥ の代わりにバックスラッシュを入力します。
settings-copy-select = 選択したらコピー
settings-paste-right = 右クリックで貼り付け
settings-paste-middle = 中クリックで貼り付け
settings-trim = コピーするときに行頭の余白を除く
settings-trim-detail = 選んだ行にそろって付いている、行頭の空白だけを除きます。
settings-program-copy = プログラムからのコピーを許可
settings-program-copy-detail = ターミナルの中のプログラムが、クリップボードに書き込めるようになります（OSC 52）。SSH でつないだ先も含みます。読み取りはできません。

sidebar-label = プロジェクトとタスク
sidebar-search = プロジェクト・タスクを検索
sidebar-search-none = 一致するプロジェクト・タスクはありません
sidebar-rows-failed = 取得できません
project-add = プロジェクトを追加
project-add-hint = フォルダを選択してプロジェクトを追加
task-new = 新しいタスク
task-project = プロジェクト
task-title = タスク
task-title-example = 例: ログイン後のリダイレクトを直す
task-worktree = worktree を作る
task-branch = ブランチ名
task-branch-example = 空欄なら自動で付けます
task-create = 作成
task-creating = 作成中…
task-worktree-incomplete = .worktreeinclude に書かれたファイルの一部を、worktree にコピーできませんでした。詳細は log.txt にあります
task-worktree-stale = 最新のコミットを取得できませんでした。worktree は、前回取得したコミットから作成しています
task-menu = { $task } のメニュー
task-rename = 名前を変更…
task-rename-title = タスクの名前を変更
task-rename-submit = 変更
task-remove = 削除…
task-remove-title = 「{ $task }」を削除しますか？
task-remove-detail = 会話の記録ごと削除し、実行中のターミナルを終了します。フォルダとファイルは残ります。
task-remove-worktree = worktree も削除
task-remove-unsaved = 保存していないファイルが { $count } 件あります。変更は失われます。
task-remove-worktree-detail = 会話の記録ごと削除し、実行中のターミナルを終了します。worktree のフォルダは、.env など Git で管理していないファイルも含めて削除します。
task-remove-submit = 削除
task-removing = 削除中…
project-fold = { $project } のタスク一覧を折りたたむ
project-unfold = { $project } のタスク一覧を展開
project-menu = { $project } のメニュー
project-remove = 一覧から削除…
project-remove-title = 「{ $project }」を一覧から削除しますか？
project-remove-detail = { $count ->
    [0] フォルダとファイルは残ります。
   *[other] このプロジェクトのタスク { $count } 件も、会話の記録ごと削除し、実行中のターミナルを終了します。フォルダとファイルは残ります。
  }
project-remove-submit = 一覧から削除
dialog-cancel = キャンセル
dialog-close = 閉じる

tab-new = 新しいタブ
tab-new-other = プラグインで開く
tab-terminal = { $number ->
    [1] Terminal
   *[other] Terminal { $number }
  }
tab-command = { $number ->
    [1] { $command }
   *[other] { $command } { $number }
  }
tab-close = { $tab } を閉じる
tab-list = 開いているタブ（{ $count }）
notice-place = { $project } ・ { $task }
notice-open = 開く
tab-working = 作業中
tab-blocked = 確認待ち
tab-done = 完了
tab-error = エラー
tab-menu = { $tab } のメニュー
tab-split = タブを分割
group-close = タブグループを閉じる
group-close-title = タブグループを閉じますか？
tab-close-title = 「{ $tab }」を閉じますか？
tab-close-detail = { $count ->
    [1] 中で動いているコマンドも終了します。
   *[other] タブ { $count } 件をすべて閉じます。中で動いているコマンドも終了します。
  }
tab-close-submit = 閉じる
save-title = 「{ $file }」の変更を保存しますか？
save-title-many = { $count } 件のファイルの変更を保存しますか？
save-detail = 保存しないと、変更は失われます。
save-discard = 保存しない
save-failed = 保存できないファイルがあります。タブを開いて確認してください
tab-none = タブがありません。「+」で開けます
chat-asks-permission = [{ $number }] 許可を求めています: { $what }
chat-asks-question = [{ $number }] 質問: { $what }
chat-failed = エラーが発生しました: { $detail }
chat-new = 新しい会話
tab-chat = { $number ->
    [1] 会話
   *[other] 会話 { $number }
  }
chat-missing = 会話が見つかりません
chat-welcome = { $agent } に何を頼みますか？
chat-past = 前の会話
chat-timeline = やり取り
chat-copy = コピー
chat-input = メッセージ
chat-input-example = メッセージを入力（Shift + Enter で改行）
chat-agent = エージェント
chat-mode = モード
chat-send = 送信
chat-send-later = 今の作業が終わったら送信
chat-stop = 停止
chat-stop-force = 強制的に停止
chat-queue = 送信待ち
chat-queue-back = 送信をやめて入力欄に戻す
chat-starting = 起動中
chat-stopping = 停止中
chat-took = { $minutes ->
    [0] { $seconds } 秒
   *[other] { $minutes } 分 { $seconds } 秒
  }
chat-work = 作業 { $count } 件
chat-thought = 考えた内容
chat-work-execute = コマンドの実行
chat-work-edit = ファイルの変更
chat-work-read = ファイルの読み取り
chat-work-search = 検索
chat-work-other = その他
chat-plan = 作業リスト（{ $count } 件中 { $done } 件完了）
chat-tool-failed = 失敗
chat-tool-cancelled = 中止
chat-content-other = この内容は表示できません（{ $kind }）
chat-open-file = ファイルを開く
chat-permission-title = この操作を許可しますか？
chat-permission-plan = この計画で進めますか？
chat-permission-waiting = 許可の確認待ち
chat-permission-none = 許可の確認（答えずに終了）
chat-permission-allowed = 許可: { $choice }
chat-permission-rejected = 拒否: { $choice }
chat-allow-once = 許可
chat-allow-always = 今後も許可
chat-reject-once = 拒否
chat-reject-always = 今後も拒否
chat-ask-more = ほかに { $count } 件の確認があります
chat-question-submit = 回答
chat-question-skip = 答えずに進める
chat-question-skipped = 答えずに進めました
chat-end-stopped = 停止しました
chat-end-limit = エージェントの上限に達したため、途中で終わりました
chat-end-refused = エージェントが、この依頼には応じられないと返しました
chat-end-failed = エラーで終わりました
chat-end-closed = 途中で終わりました。メッセージを送ると、続きから再開します
chat-note-fresh = エージェントが前のやり取りを読み込めなかったため、新しい会話として続けます
chat-note-unset = 「{ $name }」を { $value } にできませんでした
chat-setup-title = { $agent } と会話するための部品をインストールします
chat-setup-submit = インストール
chat-setup-busy = インストール中…
chat-auth-title = { $agent } にログインしていません
chat-auth-detail = ターミナルで { $agent } を起動してログインしてから、もう一度試してください
chat-version-title = { $agent } のバージョンに対応していません
chat-problem-title = { $agent } を起動できませんでした
chat-retry = もう一度試す
page-missing = 「{ $page }」を表示できません。プラグインが有効か確認してください
side-right = 右
side-left = 左
side-down = 下
side-up = 上
pane-place = 表示位置を変更
pane-detach = グループから外す
pane-close = 閉じる
pane-close-others = その他を閉じる
pane-close-others-title = その他のタブを閉じますか？
pane-zoom = このタブだけを広げる
pane-unzoom = 元の大きさに戻す

running-title = 開いているターミナル
running-none = 開いているターミナルはありません
running-place = { $project } / { $task }
running-busy = コマンドを実行中
running-idle = 入力待ち
running-stop = 終了

panel-label = サイドパネル
panel-open = サイドパネルを開く
panel-close = サイドパネルを閉じる
panel-files = ファイル
panel-outline = 見出し
panel-search = 検索
panel-no-task = タスクを開くと、ここに表示されます

file-tree = ファイルの一覧
file-tree-empty = ファイルがありません
file-tree-more = ほかに { $count } 件あります
file-mark-changed = 変更あり
file-mark-added = 新規
file-mark-conflicted = 競合
file-mark-letter-changed = M
file-mark-letter-added = A
file-mark-letter-conflicted = !
file-menu = { $file } のメニュー
file-open = 開く
file-reveal = Finder で表示
file-none = 表示するファイルが指定されていません
file-binary = この形式のファイルは、ここでは表示できません
file-open-outside = 既定のアプリで開く
file-save = 保存
file-conflict-changed = ほかで書き換えられました
file-conflict-gone = このファイルは削除されています
file-compare = 比較
file-reload = 編集を破棄して読み直す
file-overwrite = 上書き保存
file-recreate = 作り直して保存
file-later = 後で決める
file-comparing = ほかで書き換えられた内容と比較しています
file-compare-close = 比較をやめる
file-keep-mine = 編集を残す
file-take-theirs = 書き換えられた内容に戻す
file-locked-outside = 閲覧のみ（作業フォルダの外）
file-locked-packed = 閲覧のみ（圧縮ファイルの中）
file-locked-denied = 閲覧のみ（書き込みの権限なし）
file-locked-encoding = 閲覧のみ（保存すると元の文字が変わるため）
file-bom = { $encoding }（BOM 付き）
file-crlf = CRLF
file-cursor = { $line } 行 { $column } 列
file-selected = { $count } 文字を選択
file-find = このファイルを検索
file-search-in = このフォルダの中を検索
quick-open = 名前でファイルを開く
quick-open-hint = ファイル名（# で関数名、: で行番号）
quick-open-wait = ファイルを調べています…
symbol-letter-function = ƒ
symbol-letter-type = T
symbol-letter-value = =
search-contents = すべてのファイルから検索
search-results = 検索結果
search-names = ファイル名
search-count = { $lines } 件（{ $files } ファイル）
search-running = 検索しています…
search-more = 多すぎるため、途中までの結果です
search-narrow = 検索するファイルを絞り込む
search-include = 含めるファイル（例: *.ts, src）
search-exclude = 除くファイル（例: *.test.ts, docs）
search-ignored = git が無視するファイルも検索
search-folder = { $folder } の中
search-folder-clear = フォルダの指定をやめる
view-modes = 表示の切り替え
view-rich = 編集
view-source = ソース
view-both = 並べて表示
view-view = プレビュー
zoom-in = 拡大
zoom-out = 縮小
zoom-fit = 枠に合わせる
zoom-actual = 実際の大きさ
zoom-scale = { $percent }%
zoom-size = { $width } × { $height }
image-copy = 画像をコピー
diagram-label = 図
diagram-problem = 図の書き方に間違いがあります: { $detail }
notebook-output = 実行結果
notebook-failed = ノートブックとして読み込めません
outline-none = 見出しも関数もありません
outline-no-file = ファイルを開くと、見出しや関数の一覧が表示されます
outline-fold = 開く・閉じる
media-failed = この形式は、ここでは再生できません
office-wait = 表示の準備をしています…
archive-filter = 名前で絞り込む
archive-count = { $count } 件
archive-more = ほか { $count } 件は表示していません
archive-locked = パスワード付き
archive-password-title = パスワードを入力
archive-password-submit = 開く
archive-password = パスワード
book-before = 前の章
book-after = 次の章
book-place = { $at } / { $all } 章
database-table = 表
database-view = { $name }（ビュー）
database-empty = 表がありません
database-none = 行がありません
database-rows = { $from }〜{ $to } 行目
database-before = 前の行
database-after = 次の行
database-null = NULL
database-bytes = バイナリ（{ $size }）
font-sample = いろはにほへと The quick brown fox 0123456789
font-letters = あいうえお アイウエオ 漢字
font-failed = フォントとして読み込めません
link-open-title = ブラウザーで開きますか？
link-open = 開く
error-view-large = 大きすぎるため、ここでは表示できません
error-view-convert = この文書は、ここでは表示できません
error-view-password = パスワードが違うか、入力されていません
error-view-archive = 壊れているか、対応していない形式です
error-view-database = SQLite のデータベースとして読み込めません
error-view-image = 画像として読み込めません
md-bold = 太字
md-italic = 斜体
md-strike = 打ち消し線
md-code = コード
md-link = リンク
md-lines = 見出しとリスト
md-check = 完了
md-h1 = 見出し 1
md-h2 = 見出し 2
md-h3 = 見出し 3
md-list = 箇条書き
md-numbers = 番号付きリスト
md-checks = チェックリスト
md-quote = 引用
md-code-block = コードブロック
md-table = 表
md-diagram = 図（Mermaid）
md-fold = 折りたたみ
md-rule = 区切り線
table-filter = 表の中を絞り込む
table-rows = { $count } 行
table-found = { $all } 行のうち { $count } 行
table-large = 大きいため、閲覧のみ
table-menu = 表のメニュー
table-cell = セルの内容
table-sort = この列で並べ替え
table-row-above = 上に行を挿入
table-row-below = 下に行を挿入
table-row-remove = 行を削除
table-column-left = 左に列を挿入
table-column-right = 右に列を挿入
table-column-remove = 列を削除
error-search-regex = 正規表現の書き方が正しくありません: { $detail }
error-search-glob = ファイル名の書き方が正しくありません: { $detail }
file-unsaved = ● { $file }
file-show-hidden = 「.」で始まるファイルを表示
file-show-ignored = git が無視するファイルを表示
file-collapse = フォルダをすべて閉じる
file-tools = ファイルの一覧のメニュー
file-new = 新しいファイル…
folder-new = 新しいフォルダ…
file-new-title = 新しいファイル
folder-new-title = 新しいフォルダ
file-new-submit = 作成
file-name = 名前
file-name-in = 名前（{ $folder } の中）
file-rename = 名前を変更…
file-rename-title = 名前を変更
file-rename-submit = 変更
file-duplicate = 複製
file-trash = ゴミ箱に入れる
file-copy = コピー
file-paste = ペースト
file-copy-path = パスをコピー
file-copy-relative = 相対パスをコピー

terminal-input = ターミナルの入力
terminal-none = タスクを開いていません。サイドバーでタスクを選択してください
terminal-no-project = プロジェクトがありません。サイドバーの「プロジェクトを追加」で追加できます
terminal-no-task = タスクがありません。サイドバーで作成できます
find-label = ターミナルを検索
find-count = { $index } / { $count }
find-many = { $count } 件以上
find-none = 見つかりません
find-older = 上へ
find-previous = 前へ
find-next = 次へ
find-invalid = 正規表現の間違い
find-case = 大文字と小文字を区別
find-word = 単語単位で検索
find-regex = 正規表現を使う
find-instead = 置換後の文字
find-replace = 置換
find-replace-all = すべて置換
find-replace-toggle = 置換の欄を開く・閉じる
find-newer = 下へ
terminal-link = ⌘ を押しながらクリックで開く: { $link }
terminal-lost = バックグラウンドのプロセスが終了し、すべてのタブの作業が止まりました
terminal-ended = シェルが終了しました
terminal-reopen = 開き直す
terminal-replace = すべて終了して開く

cli-not-running = { -app } が起動していません
cli-misused = 使い方が違います: { $words }。「{ $name } help」で使い方を表示します
cli-usage =
    使い方: { $name } <対象> <操作> [引数]

    project list                        プロジェクトの一覧（番号、表示名、フォルダ、選んだアイコン）
    project add [フォルダ]              プロジェクトを追加し、その番号を出す
    project rename <番号> <名前>        表示名を変更。'' を渡すと、フォルダの名前に戻す
    project icon <番号> <画像>          アイコンの画像を変更。'' を渡すと、自動の表示に戻す
    project move <番号> <順番>          上からその順番に動かす
    project remove <番号> [--force]     プロジェクトを一覧から削除（フォルダは残る）。タスクが残っていると断る

    task list                           タスクの一覧（番号、プロジェクト、名前、worktree のフォルダ）
    task add <名前> [--project 番号] [--worktree] [--branch 名前] [--wait]
                                        タスクを追加し、その番号を出す。--worktree を付けると、専用の worktree を作り、
                                        そこで作業する。--branch は、そのブランチの名前（省略すると自動）。
                                        --wait を付けると、プラグインの準備（セットアップのコマンドなど）が終わるまで待つ
    task rename <番号> <名前>           タスクの名前を変更
    task open <番号>                    タスクを画面に出す
    task remove <番号> [--force] [--keep]
                                        タスクを、専用の worktree と一緒に削除。コミットしていない変更などが
                                        残っていると断る。.env など、.gitignore で除いたファイルは
                                        断らずに消える。--keep を付けると、worktree は残す

    tab list [--task 番号]              タブの一覧（番号、前に出ているか、動いているコマンド、
                                        状態: working・blocked・done・error。done と error は、画面で見ると消える）
    tab open [--task 番号] [--kind 種類] [--data JSON]
                                        タブを開き、その番号を出す。--kind は、開くものの種類（省略するとターミナル。
                                        プラグインのページは <プラグイン>.<ページ>）、--data は、種類ごとに決まっている値
    tab split [タブ] [--side 向き] [--kind 種類] [--data JSON]
                                        タブを分割して開き、その番号を出す
    tab focus <タブ>                    タブを画面に出す
    tab send <タブ> <文字> [--enter]    文字を打ち込む。--enter を付けると、続けて Enter を押す。シェルでは、文字の中の改行でも実行される
    tab read [タブ] [--lines 行数]      画面の文字を出す。行数を付けると、流れて消えた分も含めた最後のその行数
                                        （10000 行まで）
    tab label <タブ> <文字>             動いているコマンドのタブの、名前の後ろに短い文字を付ける。コマンドが終わると消える。
                                        空の文字なら外す。何も動いていないと断る
    tab move <タブ> <順番> [--inside]   タブ列の左からその順番に動かす。--inside を付けると、グループの中でその順番に動かす
    tab join <タブ> <相手> [--side 向き]  相手の横に並べて、1 つのグループにする
    tab place <タブ> <向き>             グループの中の、その端に動かす
    tab detach <タブ>                   グループから外す
    tab resize <タブ> <割合> [--side 向き]  一番近い分割の境目を動かし、タブの側をその割合（10〜90 %）にする。
                                        --side を付けると、その側にある境目を動かす
    tab equalize [--task 番号]          分割の大きさをそろえる
    tab close <タブ> [--force]          タブを閉じる

    file open <ファイル> [--task 番号]  ファイルをタブで開き、その番号を出す。a.rs:12 のように書くと、その行を見せる
    chat list [--task 番号]             エージェントとの会話の一覧（番号、タスク、タブ、相手、状態、名前）
    chat open [--task 番号] [--agent 名前] [--text 指示]
                                        会話をタブで開き、その番号を出す。--agent は、相手のプラグイン（省略すると、
                                        最後に使ったもの）、--text は、初めの指示
    chat send <会話> <文字>             指示を送る。作業の途中なら、終わってから届く
    chat read <会話> [--turns 数]       最後の返事を出す。答えを待っているときは、その中身も出す。--turns を付けると、
                                        最後のその数のやり取りを、指示と作業も含めて出す
    chat wait <会話> [--seconds 秒]     作業が終わるか、答えが必要になるまで待ち、状態を出す（省略すると 600 秒まで）
    chat answer <会話> <答え> [--ask 番号]
                                        許可の確認（選択肢の番号か名前）か、質問（答えか、項目ごとの JSON）に答える。
                                        空の文字を渡すと、質問に答えずに進める
    chat stop <会話>                    作業を止め、送っていなかった指示を出す。もう一度呼ぶと、強制的に止める
    chat options <会話>                 モデルや権限モードなど、選べる項目の一覧（項目、今の値、選べる値）
    chat set <会話> <項目> <値>         選べる項目の値を変更
    chat setup <会話>                   会話に必要なものをインストールして、エージェントを起動する
    panel open <名前>                   サイドパネルを開き、その画面を出す（files: ファイル、search: 検索、outline: 見出し）
    panel close                         サイドパネルを閉じる
    notice show <タイトル> [--detail 本文] [--tab タブ | --task 番号]
                                        通知を出す。出す場所と音は、設定の「通知」に従う。押すと、そのタブかタスクに移る

    config list [--project 番号]        設定の一覧
    config set <項目> <値> [--project 番号]
                                        設定を変更し、保存した値を出す（例: config set terminal.font_size 14）
    config reset <項目> [--project 番号]
                                        設定を元に戻す

    plugin list                         プラグインの一覧（名前、有効か、バージョン、表示名）
    plugin choices <名前> <項目>        設定の選択肢（値、表示名）
    plugin rows <名前> [--task 番号]    サイドバーに出す行（見出し、値、割合、説明、色）
    plugin enable <名前>                プラグインを有効にする
    plugin disable <名前>               プラグインを無効にする
    <プラグイン> <操作> [引数]          プラグインのコマンドを動かす
    quote <文字>...                     シェルに打ち込めるように囲んで出す


    <タブ> は「3.7」のような番号、<向き> は right・left・up・down です。<会話> は、会話の番号か、出ているタブの番号です。
    省略すると、[タブ] と notice show の --tab は今いるタブ、tab open・tab equalize・chat open の --task は今いるタスク
    （tab list と chat list は、すべてのタスクのものを出す）、[フォルダ] は今いるフォルダ、
    task add の --project は今いるフォルダのプロジェクトになります。
    config の --project は、そのプロジェクトだけの値にします（プラグインの設定で使えます）。
    テーマは、項目を themes.<名前> にし、title・base（light か dark）・colors の JSON を渡して作ります。
    ショートカットは、項目を shortcuts.<操作> か shortcuts.<プラグイン>.<操作> にし、cmd+shift+t のように書きます。"" を渡すと外します。
    削除と tab close は、コマンドが動いていると断ります。--force を付けると、止めて実行します。
    開いたタブは後ろで開きます。画面に出すには tab focus を使います。
    「--」で始まる値は、前に「--」を付けて渡します（例: tab send 3.7 -- --help）。
    --json を付けると、結果を JSON で出します。
    終了コードは、0 が成功、1 が失敗（引数の値の間違いなど）、2 が書き方の間違い、3 が未起動です。
    tab list の「動いているコマンド」は、始まる前や合間にも空になります。終わりを待つには、打ち込む文字の最後で
    ファイルに書かせます（例: tab send 3.7 'npm test && echo 0 > /tmp/done || echo 1 > /tmp/done' --enter）。

cli-no-task = どのタスクか分かりません。--task か環境変数 TASK_ID で、番号を指定してください
cli-no-tab = どのタブか分かりません。番号を指定してください
cli-plugins = プラグインのコマンド:

error-plugin-unknown = プラグインが見つかりません: { $plugin }
error-plugin-off = プラグイン「{ $plugin }」は無効です。設定の「プラグイン」で有効にすると使えます
error-plugin-broken = プラグイン「{ $plugin }」の plugin.toml に間違いがあります: { $detail }
error-plugin-failed = { $command } でエラーが発生しました: { $detail }
error-config-shared = この設定は、プロジェクトごとには変えられません: { $key }
error-command-unknown = コマンドが見つかりません: { $command }
error-command-arguments = コマンドの引数が正しくありません: { $command }
error-tab-unknown = タブが見つかりません: { $tab }
error-tab-elsewhere = 別のタスクのタブとは並べられません
error-tab-data = タブに保存する内容が大きすぎます（64 KB まで）
error-tab-kind = この種類のタブは開けません: { $kind }
error-tab-not-terminal = ターミナルのタブではありません: { $tab }（{ $kind }）
error-tab-label = このタブには文字を付けられません。コマンドが動いている間だけ付けられます: { $tab }
error-tab-border = 動かせる分割の境目がありません: { $tab }
error-unsaved = 保存していない変更があります。失ってもよければ、--force を付けてください: { $files }
error-chat-unknown = 会話が見つかりません: { $chat }
error-chat-agent = 「{ $agent }」とは会話できません。プラグインが有効か確認してください
error-chat-no-agent = 会話できるプラグインがありません。設定の「プラグイン」で有効にしてください
error-chat-blank = 送る内容を入力してください
error-chat-not-asking = この会話は、答えを待っていません
error-chat-answer = 選べない答えです。選び直してください
error-chat-option = 選べる項目にありません: { $option }
error-chat-value = 選べない値です
error-busy = コマンドが動いています。止めてよければ、--force を付けてください
error-project-tasks = タスクが { $count } 件残っています。一緒に削除してよければ、--force を付けてください
error-task-chats = 会話が { $count } 件あります。一緒に削除してよければ、--force を付けてください
error-project-unknown = プロジェクトが見つかりません: { $project }
error-project-outside = このフォルダは、どのプロジェクトにも入っていません: { $folder }
error-project-icon = アイコンに使えません: { $path }。PNG・JPEG・HEIC・WebP・GIF・ICO・ICNS と、単純な SVG を使えます
error-background = 背景画像に使えません: { $path }。PNG・JPEG・HEIC・WebP と、30 MB までの GIF を使えます
error-config-unknown = 設定の項目が見つかりません: { $key }
error-config-value = 設定「{ $key }」に使えない値です: { $value }
error-config-choice = 設定「{ $key }」に使えない値です: { $value }（使える値: { $choices }）
error-shortcut-unreadable = ショートカットの書き方が違います: { $keys }（例: cmd+shift+t）
error-shortcut-input = { $keys } はターミナルの入力に使うため、設定できません。⌘ を含む組み合わせにしてください
error-shortcut-system = { $keys } は macOS の標準のショートカットのため、設定できません
error-shortcut-taken = { $keys } は、すでに shortcuts.{ $by } で使っています
error-tab-ended = タブのシェルはもう終了しています: { $tab }
error-unexpected = 予期しないエラーが発生しました
error-close = エラーを閉じる
error-task-title-blank = タスク名を入力してください
error-task-unknown = タスクが見つかりません
error-task-unprepared = タスク { $task } は作成しましたが、プラグインの準備が失敗しました。理由は、タスクのタブか log.txt にあります
error-worktree-unavailable = worktree を作成できません。Git で管理していないフォルダか、まだコミットがありません
error-worktree-branch-name = ブランチ名に使えない文字が入っています: { $branch }
error-worktree-branch-taken = このブランチ名は、すでに使われています: { $branch }
error-worktree-not-committed = worktree を作成できません。origin の既定のブランチに、このフォルダがまだありません: { $folder }
error-worktree-failed = worktree を作成できませんでした。詳細は log.txt にあります
error-worktree-changed = コミットしていない変更が残っています: { $folder }
error-worktree-detached = どのブランチにも入っていないコミットがあります: { $folder }
error-worktree-nested = 中に別の worktree があります: { $folder }
error-worktree-submodule = サブモジュールがあるため、自動では削除できません: { $folder }
error-worktree-pinned = git worktree lock でロックされています: { $folder }
error-worktree-away = worktree の場所が見つかりません。ディスクが接続されているか確認してください: { $folder }
error-worktree-stuck = worktree を削除できませんでした。詳細は log.txt にあります: { $folder }
error-store-in-use = { -app } がもう 1 つ開いています。そちらを使うか、終了してから開き直してください
error-store-newer = データが新しいバージョンの { -app } で作成されているため、開けません。{ -app } を更新してください
error-settings =
    設定ファイルを読み書きできませんでした。書き方の間違いがないか確認してください: { $path }
    { $detail }
error-store-failed = データを読み書きできませんでした
error-store-open = データのファイルを開けませんでした。壊れている可能性があります: { $path }
error-store-full = ディスクの空きが足りず、保存できませんでした
error-folder-missing = フォルダが見つかりません: { $path }
error-project-folder-missing = 作業するフォルダが見つかりません。元の場所に戻すと開けます: { $path }
error-file-outside = 作業フォルダの外にあるため、変更できません: { $path }
error-file-missing = 見つかりません。移動または削除された可能性があります: { $path }
error-file-denied = アクセス権がありません: { $path }
error-file-used = 作った後に中身が入っているため、元に戻しません: { $path }
error-file-taken = 同じ名前のものが、すでにあります: { $path }
error-file-changed = 開いた後に、ほかで書き換えられています: { $path }
error-file-letter = 「{ $letter }」は、このファイルの文字コード（{ $encoding }）では保存できません
error-file-failed = 読み書きできませんでした。詳細は log.txt にあります: { $path }
error-panel-unknown = この名前の画面はありません: { $view }（使える名前: { $choices }）
error-link = 開けませんでした。ファイルが移動または削除されたか、対応していないリンクです
error-shell-missing = シェルが見つかりません: { $path }。設定の「シェル」に、/bin/zsh のような完全なパスを入力してください
error-terminal-failed = ターミナルを開けませんでした
error-terminal-lost = ターミナルを動かすバックグラウンドのプロセスに接続できませんでした
error-terminal-version = { $count ->
    [0] 前のバージョンの { -app } が開いたままです。終了してから、もう一度開いてください
   *[other] 前のバージョンの { -app } で開いたターミナルが { $count } 件動いています。このバージョンで開いたり削除したりするには、すべて終了する必要があります。中で動いている作業も止まります
  }
error-terminal-stop = ターミナルを終了できませんでした
error-update-network = アップデートを取得できませんでした。インターネットの接続を確認して、もう一度お試しください
error-update-signature = ダウンロードしたファイルが配布元のものか確認できないため、アップデートを中止しました
error-update-place = アプリのある場所に書き込めません。「アプリケーション」フォルダに移してから、もう一度お試しください
error-update-denied = アプリを書き換える許可がないため、アップデートを中止しました
error-update-failed = アップデートできませんでした。詳細は log.txt にあります

menu-about = { -app } について
menu-settings = 設定…
menu-hide = { -app } を非表示
menu-hide-others = ほかを非表示
menu-show-all = すべてを表示
menu-quit = { -app } を終了
menu-quit-all = 完全に終了…
menu-file = ファイル
menu-tab-new = 新しいタブ
menu-pane-close = タブを閉じる
menu-file-open = 名前でファイルを開く…
menu-file-save = 保存
menu-edit = 編集
menu-undo = 取り消す
menu-redo = やり直す
menu-cut = カット
menu-copy = コピー
menu-paste = ペースト
menu-select-all = すべてを選択
menu-find = 検索…
menu-panel-search = すべてのファイルから検索…
menu-pane = 表示
menu-split-right = 右に分割
menu-split-down = 下に分割
menu-focus-left = 左の分割を選択
menu-focus-right = 右の分割を選択
menu-focus-up = 上の分割を選択
menu-focus-down = 下の分割を選択
menu-pane-zoom = タブを広げる・元に戻す
menu-pane-equalize = 分割の大きさをそろえる
menu-panel = サイドパネルを開く・閉じる
menu-panel-outline = 見出しと関数の一覧
menu-panel-files = ファイルの一覧
menu-window = ウインドウ
menu-minimize = しまう
menu-fullscreen = フルスクリーンにする
menu-tab-next = 次のタブ
menu-tab-previous = 前のタブ
menu-tab-pick = タブを選択
menu-tab-number = { $number } 番目のタブ
menu-tab-last = 最後のタブ
menu-task-next = 次のタスク
menu-task-previous = 前のタスク
menu-terminals = 開いているターミナル…

quit-chats-title = 作業中の会話が { $count } 件あります。終了しますか？
quit-chats-detail = エージェントの作業は途中で止まります。次に開いたときに、続きから再開できます。
quit-submit = 終了
quit-all-title = 開いているターミナル { $count } 件を終了しますか？
quit-all-detail = 中で動いている作業も止まります。「{ -app } を終了」なら、アプリを閉じても作業は続きます。
quit-all-submit = 完全に終了
