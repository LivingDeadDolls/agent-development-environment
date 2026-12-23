app-name = { -app }

activity-bar-label = アクティビティバー
settings-open = 設定
settings-title = 設定
settings-pages = 設定の分類
settings-page-general = 一般
settings-page-appearance = 表示
settings-page-terminal = ターミナル
settings-section-language = 言語
settings-section-confirm = 確認
settings-section-file = 設定ファイル
settings-section-update = アップデート
settings-section-start = 起動
settings-section-text = 文字と表示
settings-section-keys = キー入力
settings-section-copy = コピーと貼り付け
settings-unit-px = px
settings-unit-percent = %
settings-unit-times = 倍
settings-unit-lines = 行
settings-language = 表示する言語
settings-language-detail = 今は日本語だけです。
settings-language-ja = 日本語
settings-version = バージョン
settings-update-detail = アップデートの確認は、アプリの配布を始めてから使えます。
settings-update-check = 確認
settings-update-auto = 自動で確認
settings-update-auto-detail = アプリを開いたときに、新しいバージョンがあるか確認します。配布を始めてから使えます。
settings-confirm-close = 動いているタブを閉じる前に確認
settings-confirm-close-detail = コマンドを実行しているタブを閉じるとき、確認の画面を出します。
settings-file = config.toml
settings-file-detail = 設定はこのファイルに保存しています。直接書き換えると、このアプリに戻ったときに反映されます。
settings-file-open = 開く
settings-theme = テーマ
settings-theme-system = システムに合わせる
settings-theme-light = ライト
settings-theme-dark = ダーク
settings-zoom = 画面の拡大率
settings-zoom-detail = 文字やボタンを含めて、画面全体を拡大・縮小します。
settings-animation = アニメーション
settings-animation-detail = ボタンの色や矢印の向きを、なめらかに切り替えます。
settings-dim = 入力先でないタブを暗くする
settings-dim-detail = 分割して並べているとき、いま入力しているタブが見分けやすくなります。
settings-shell = シェル
settings-shell-detail = 次に開くターミナルから使います。空欄なら、Mac のログインシェルです。
settings-shell-default = 例: /bin/bash
settings-font = フォント
settings-font-detail = Mac に入っているフォントの名前を入力します。空欄なら Menlo です。日本語はヒラギノ角ゴで表示します。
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
settings-scrollback-detail = アプリを開き直した後は、最後の約 1 MB までです。
settings-shift-enter = Shift+Enter で改行
settings-shift-enter-detail = Claude Code などの入力欄で、送信せずに改行します。オフにすると Enter と同じ動きになります。
settings-option = Option キーを Alt として使う
settings-option-detail = Option と文字のキーの組み合わせを、プログラムのショートカットに使います。オンの間は、Option で記号を入力できません。
settings-yen = ¥ キーで \ を入力
settings-yen-detail = 日本語配列のキーボードで、¥ の代わりにバックスラッシュを入力します。
settings-copy-select = 選択したらコピー
settings-copy-select-detail = 文字を選んで指を離すと、すぐにコピーします。
settings-paste-right = 右クリックで貼り付け
settings-paste-middle = 中クリックで貼り付け
settings-trim = コピーするときに行頭の余白を除く
settings-trim-detail = 選んだ行にそろって付いている、行頭の空白だけを除きます。
settings-program-copy = プログラムからのコピーを許可
settings-program-copy-detail = ターミナルの中のプログラムが、クリップボードに書き込めるようになります（OSC 52）。SSH でつないだ先も含みます。読み取りはできません。

sidebar-label = プロジェクトとタスク
sidebar-search = プロジェクト・タスクを検索
sidebar-search-none = 一致するプロジェクト・タスクはありません
project-add = プロジェクトを追加
project-add-hint = フォルダを選択してプロジェクトを追加
task-new = 新しいタスク
task-project = プロジェクト
task-title = タスク
task-title-example = 例: ログイン後のリダイレクトを直す
task-create = 作成
task-menu = { $task } のメニュー
task-rename = 名前を変更…
task-rename-title = タスクの名前を変更
task-rename-submit = 変更
task-remove = 削除…
task-remove-title = 「{ $task }」を削除しますか？
task-remove-detail = 一覧から削除し、実行中のターミナルを終了します。フォルダとファイルは残ります。
task-remove-submit = 削除
project-fold = { $project } のタスク一覧を折りたたむ
project-unfold = { $project } のタスク一覧を展開
project-menu = { $project } のメニュー
project-remove = 一覧から削除…
project-remove-title = 「{ $project }」を一覧から削除しますか？
project-remove-detail = { $count ->
    [0] フォルダとファイルは残ります。
   *[other] このプロジェクトのタスク { $count } 件も一覧から削除し、実行中のターミナルを終了します。フォルダとファイルは残ります。
  }
project-remove-submit = 一覧から削除
dialog-cancel = キャンセル
dialog-close = 閉じる

tab-new = 新しいターミナル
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
tab-menu = { $tab } のメニュー
tab-split = タブを分割
group-close = タブグループを閉じる
group-close-title = タブグループを閉じますか？
tab-close-title = 「{ $tab }」を閉じますか？
tab-close-detail = { $count ->
    [1] 中で動いているコマンドも終了します。
   *[other] ターミナル { $count } 件がすべて終了します。中で動いているコマンドも終了します。
  }
tab-close-submit = 閉じる
tab-none = タブがありません。「+」でターミナルを開けます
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

running-title = 動いているターミナル
running-none = 動いているターミナルはありません
running-place = { $project } / { $task }
running-busy = コマンドを実行中
running-idle = 入力待ち
running-stop = 終了

terminal-input = ターミナルの入力
terminal-none = タスクを開いていません。サイドバーでタスクを選択してください
find-label = ターミナルを検索
find-count = { $index } / { $count }
find-many = { $count } 件以上
find-none = 見つかりません
find-older = 上へ
find-newer = 下へ
terminal-link = ⌘ を押しながらクリックで開く: { $link }
terminal-lost = ターミナルを動かす裏のプロセスが終了しました
terminal-reopen = 開き直す
terminal-replace = すべて終了して開く

error-unexpected = 予期しないエラーが発生しました
error-close = エラーを閉じる
error-task-title-blank = タスク名を入力してください
error-task-unknown = タスクが見つかりません
error-store-in-use = { -app } がもう 1 つ開いています。そちらを使うか、終了してから開き直してください
error-store-newer = データが新しいバージョンの { -app } で作成されているため、開けません。{ -app } を更新してください
error-settings = 設定ファイルを読み書きできませんでした。書き方の間違いがないか確認してください: { $path }
error-store-failed = データを読み書きできませんでした
error-folder-missing = フォルダが見つかりません: { $path }
error-link = 開けませんでした。ファイルが移動または削除されたか、対応していないリンクです
error-shell-missing = シェルが見つかりません: { $path }。設定の「シェル」に、/bin/zsh のような完全なパスを入力してください
error-terminal-failed = ターミナルを開けませんでした
error-terminal-lost = ターミナルを動かす裏のプロセスにつながりませんでした
error-terminal-version = { $count ->
    [0] 前のバージョンの { -app } が開いたままです。終了してから、もう一度開いてください
   *[other] 前のバージョンの { -app } で開いたターミナルが { $count } 件動いています。このバージョンで開いたり削除したりするには、すべて終了する必要があります。中で動いている作業も止まります
  }
error-terminal-stop = ターミナルを終了できませんでした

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
menu-edit = 編集
menu-undo = 取り消す
menu-redo = やり直す
menu-cut = カット
menu-copy = コピー
menu-paste = ペースト
menu-select-all = すべてを選択
menu-find = 検索…
menu-pane = 表示
menu-pane-zoom = タブを広げる・元に戻す
menu-pane-equalize = 分割の大きさをそろえる
menu-window = ウインドウ
menu-minimize = しまう
menu-fullscreen = フルスクリーンにする
menu-terminals = 動いているターミナル…

quit-all-title = 動いているターミナル { $count } 件を終了しますか？
quit-all-detail = 中で動いている作業も止まります。「{ -app } を終了」なら、アプリを閉じても作業は続きます。
quit-all-submit = 完全に終了
