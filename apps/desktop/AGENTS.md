# desktop

責務: Tauri の窓口。ウインドウ・メニュー・打たれたショートカットの受け取り（`keys.rs`）・画面からの呼び出しの中継。アプリの更新（`update.rs`）。

やらないこと: ロジック。Tauri コマンドの中身は `app-core` を呼ぶ 1 行にする。

- `tauri.conf.json` は生成物。直すのは `tauri.conf.template.json`。
- `ui/dist` を埋め込むので、先に画面のビルドが要る（`mise run` が行う）。
