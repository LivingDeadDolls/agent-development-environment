# adapter-log-file

責務: `log::warn!`・`log::error!` と panic を、ファイルと標準エラー出力に残す。

- 書くのは、失敗の原因を後から調べるための英語の説明だけ。ターミナルの入出力と、利用者が入力したものは書かない。
- ここから先（送信など）はしない。

試し方: `cargo test -p adapter-log-file`
