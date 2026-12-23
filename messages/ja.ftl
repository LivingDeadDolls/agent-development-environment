app-name = { -app }

activity-bar-label = アクティビティバー
settings-open = 設定（準備中）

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
error-store-failed = データを読み書きできませんでした
error-folder-missing = フォルダが見つかりません: { $path }
error-link = 開けませんでした。ファイルが移動または削除されたか、対応していないリンクです
error-terminal-failed = ターミナルを開けませんでした
error-terminal-lost = ターミナルを動かす裏のプロセスにつながりませんでした
error-terminal-version = { $count ->
    [0] 前のバージョンの { -app } が開いたままです。終了してから、もう一度開いてください
   *[other] 前のバージョンの { -app } で開いたターミナルが { $count } 件動いています。このバージョンで開いたり削除したりするには、すべて終了する必要があります。中で動いている作業も止まります
  }
error-terminal-stop = ターミナルを終了できませんでした

menu-about = { -app } について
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
