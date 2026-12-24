# 入れ方と配り方

## 入れ方

Apple シリコンの Mac（macOS 14 以降）で使えます。

1. [Releases](../../releases/latest) から `.dmg` をダウンロードして開き、アプリを「アプリケーション」に移します。
2. 「アプリケーション」の中のアプリを開きます。`.dmg` の中のものを開くと、アップデートできません。

Apple の証明書で署名していない版は、初めて開くときに、macOS が警告を出して止めます。入手元が確かなときだけ、次の手順で開きます。

1. アプリを一度開こうとして、警告を閉じます。
2. 「システム設定」の「プライバシーとセキュリティ」を下へスクロールし、「このまま開く」をクリックします。このボタンは、開こうとしてから約 1 時間だけ使えます。
3. 確認の画面で進み、ログインパスワードを入力します。次からは、ふつうに開けます。

この手順は、Apple の「[Mac でアプリを安全に開く](https://support.apple.com/ja-jp/102445)」と「[開発元が不明な Mac アプリを開く](https://support.apple.com/ja-jp/guide/mac-help/mh40616/mac)」によります。

## アップデート

- 設定の「一般」で確認できます。「自動で確認」がオンなら、アプリを開いたときにも GitHub に確認し、新しいバージョンがあれば右下に知らせます。入れ替えるのは、押したときだけです。
- アップデートしても、ターミナルで動いているコマンドは続きます。何も動いていないときは、表示が消えて、新しいシェルになることがあります。
- 自分でビルドしたアプリ（`mise run build`）は、確認しません。
- Apple の証明書で署名していない版では、アップデートのたびに、フォルダや通知などの許可を macOS がもう一度求めることがあります。許可が、その版だけに結び付くためです（[TN3127](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements)）。

## 配る前に用意するもの

どれも無くても `.dmg` は作れます。ただし、**更新用の鍵は、最初に配る前に用意します。** 鍵の無い版を入れた人には、次のバージョンが届きません。

### 更新用の鍵

```sh
pnpm -C ui exec tauri signer generate -w ~/.tauri/update.key   # パスワードを決める
cp ~/.tauri/update.key.pub apps/desktop/update.pub             # 公開鍵。秘密ではないので、コミットする
```

`update.key` とパスワードは、失くさないように保管します。失くすと、もう入れた人に次のバージョンを届けられません。

### Apple の証明書

[Apple Developer Program](https://developer.apple.com/programs/)（有料）に入ると、警告なしで開けるようになります。

1. [Certificates](https://developer.apple.com/account/resources/certificates/list) で「Developer ID Application」の証明書を作り、ダウンロードして開きます（[CSR の作り方](https://developer.apple.com/help/account/create-certificates/create-a-certificate-signing-request)。作れるのは Account Holder だけ）。
2. 「キーチェーンアクセス」の「自分の証明書」で、その中の鍵を右クリックし、`.p12` に書き出します。
3. `openssl base64 -A -in 証明書.p12 -out 証明書.txt`

### Secrets

GitHub のリポジトリの Settings → Secrets and variables → Actions に、次の名前で登録します。

| 名前 | 中身 |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | `update.key` の中身 |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | そのパスワード |
| `APPLE_CERTIFICATE` | `証明書.txt` の中身 |
| `APPLE_CERTIFICATE_PASSWORD` | `.p12` に書き出したときのパスワード |
| `APPLE_ID` | Apple Account のメールアドレス |
| `APPLE_PASSWORD` | [アプリ用パスワード](https://support.apple.com/ja-jp/102654) |
| `APPLE_TEAM_ID` | [Membership](https://developer.apple.com/account#MembershipDetailsCard) の Team ID |

## 配る

1. `git tag v1.2.3 && git push origin v1.2.3`。GitHub Actions が作り、**下書き**の Release に置きます。バージョンは、このタグで決まります。
2. 下書きの `.dmg` を入れて、動きを確かめます。
3. Release を公開します。使っている人に、アップデートが届くようになります。

対応する macOS の下限（`tauri.conf.template.json` の `minimumSystemVersion`）を上げると、それより古い macOS の人は、アップデートした後に開けなくなります。

手元で作るだけなら `mise run dist 1.2.3`（できるのは `target/dist/`）。鍵と証明書は、上と同じ名前の環境変数で渡します。
