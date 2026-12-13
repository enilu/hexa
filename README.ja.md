# hexa / ヘキサ

**Windows と Android 向けの、軽量で完全オフラインのパスワード保管庫。**

[English](README.md) · [简体中文](README.zh-CN.md) · 日本語

[Website](https://hexa.microapp.store/ja/) · [Download](https://hexa.microapp.store/ja/download/) · [Changelog](https://hexa.microapp.store/ja/changelog/)

Hexa はパスワードを自分の端末に保存します。アカウント、サーバー、クラウド同期、利用状況の送信、オンライン更新はありません。Windows は Rust / GPUI Kit、Android は Kotlin / Jetpack Compose を使用し、暗号化と保存処理を Rust の共通コアで実装しています。アプリのビルドと実行に JavaScript、WebView、Node.js は不要です。

![Hexa Windows](docs/assets/windows-ja.png)

Windows クライアント。画面の記録は架空のデモデータです。

## 設計理念：安全・軽量・シンプル

- **通信機能を持たない安全設計。** アカウント登録、オンラインログイン、オンライン更新や更新確認、クラウド同期、テレメトリ、ネットワーク転送は意図的に採用しません。端末間の移行は、暗号化した `.pvault` ファイルを書き出し、USB や外部メディアでオフライン転送してから読み込む方法に限定します。確認後に移行先の保管庫を置き換え、レコードの統合は行いません。
- **ネイティブ開発で軽量に。** Windows は Rust / GPUI Kit、Android は Kotlin / Jetpack Compose を使い、Rust コアを共有します。アプリに Web UI、WebView、JavaScript エンジン、Node.js ランタイムは使用しません。メモリ・CPU の負荷と実行時依存を抑えることが目標です。
- **パスワード管理に集中。** レコードの追加・編集・削除・検索・コピー、保管庫のロック、暗号化バックアップに絞ります。無関係な機能や派手な装飾は加えません。新機能は日々のパスワード管理を容易にするか、保管庫を守るためのものとし、汎用プラットフォームには広げません。

完全オフラインという境界は、インストールされたアプリに適用されます。公開サイトは紹介とダウンロードのためのものです。ソースの依存関係や新版インストーラーの取得は、アプリ外で行う別の手動操作です。

## 機能

- 登録不要のマスターパスワード解除。パスワードの再発行サービスはありません。
- パスワード記録の追加・編集・削除・検索・お気に入り。ユーザー名、URL、メモを保存できます。
- パスワードの非表示、一時表示、機密フラグと可能な範囲での自動消去を伴うコピー。
- 手動・アイドル時のロック。Windows の画面ロック／サスペンド、Android のバックグラウンド移行に対応。
- Android Keystore と永続的な試行回数制限を使った、任意のパターン解除。
- Windows と Android 間で相互に読み込める `.pvault` 暗号化バックアップ。
- 英語・簡体字中国語・日本語の UI と、保存される言語設定。

クラウド同期とネットワーク転送は設計上採用しません。ブラウザー連携と OS の自動入力サービスは現在の対象外です。

## 対応環境と使い方

| クライアント | 必要な環境 | ネイティブ UI |
| --- | --- | --- |
| Windows | Windows 11 x64、Direct3D 11 対応 GPU／ドライバー | Rust / GPUI Kit |
| Android | Android 10 / API 29 以上、arm64 または x86_64 | Kotlin / Compose |

Linux と macOS のデスクトップアプリは含まれていません。Rust コアと翻訳のテストは Windows UI と独立して実行できます。

メンテナーが公開した Release の Windows インストーラー、または署名済み Android APK を使用してください。ソースにはバイナリや署名鍵は含まれません。CI 成果物は開発用で、未署名 APK は正式なインストール用リリースではありません。

初回に 12 文字以上のマスターパスワードを設定します。**設定 → 言語** から English、简体中文、日本語、システム設定を選択できます。ロック画面からも変更できます。未対応のシステム言語は英語にフォールバックし、システムのファイル選択画面は OS の言語に従います。

解除画面はマスターパスワード入力と解除操作に集中しています。右上で言語を切り替え、**その他 → バックアップから復元** からローカル暗号化ファイルを読み込めます。パスワード作成の説明は初回作成時だけ表示します。

Windows ショートカット：`Ctrl+N` 追加、`Ctrl+S` 保存、`Ctrl+L` ロック、`Esc` 戻る。初期状態では 5 分間操作がないとロックし、待機時間の変更は今回の起動中に適用されます。

### パターン解除

マスターパスワードで開いた後、**設定 → パターン解除を有効にする** を選び、現在のマスターパスワードと、異なる点を 6 個以上つなぐ同じパターンを 2 回入力します。いつでもマスターパスワードに切り替えられます。5 回失敗すると無効になり、試行回数はプロセス再起動後も残ります。無効化される前なら、マスターパスワードで正常に開くと試行回数をリセットします。

パターンは長いパスワードより推測されやすい、端末内限定の簡易解除です。トークンは Rust で暗号化した後 Android Keystore で包まれ、バックアップには入りません。無効化、マスターパスワード変更、保管庫の復元時に取り消されます。回数制限はアプリによるもので、ハードウェア認証の保証ではありません。

### バックアップと端末間の移行

1. 元の端末で `.pvault` をローカルストレージにエクスポートします。
2. USB または外部メディアでコピーします。
3. 移行先で**エクスポート時のマスターパスワード**を入力して検証します。
4. 置き換えを確認します。既存記録の統合は行いません。

現在のマスターパスワードを変更しても、過去のバックアップは変わりません。パスワードを忘れると復旧できない場合があります。パスワードと暗号化バックアップを大切に保管し、クラウド同期フォルダーを避けてください。

### 保存場所とアップグレード

- Windows：`%LOCALAPPDATA%\Hexa\personal.pvault`。言語設定は隣の `ui-language` に別途保存します。
- Android：アプリのプライベートストレージ。アンインストールでデータと端末固有のパターン認証情報が消えるため、先にエクスポートしてください。
- Windows インストーラー：現在のユーザー用にインストールし、スタートメニューと任意のデスクトップショートカットを作成します。アンインストールしても保管庫フォルダーは保持します。

Windows のインストーラー ID は `Hexa.PersonalVault`、Android パッケージは `cn.enilu.hexa` です。別の識別子でインストールした旧版とは独立しています。旧版から暗号化 `.pvault` を書き出し、Hexa に読み込んで記録を確認してから、必要に応じて旧版を削除してください。端末固有の認証情報は移行せず、パターン解除は再設定が必要です。既存データを自動で移動・削除することはありません。言語変更は記録や暗号形式を変えません。

## ソースからのビルド

スクリプトは Windows / PowerShell 7 のビルド環境で検証しています。初回の依存取得には開発機のネットワーク接続が必要ですが、完成したアプリはオフラインで動作します。`Cargo.lock` と Gradle wrapper は維持してください。

必要なツール：Rust 1.100.1 / MSVC（ツールチェーンを固定）、Visual Studio C++ Build Tools、Windows SDK、Python 3.11+。Android は追加で JDK 17、SDK Platform 35、Build Tools 35.0.0、NDK 27.1.12297006。Windows のインストーラー作成には Inno Setup 6 が必要です。Pillow は、チェックイン済みのアイコンを再生成する場合のみ使用します。

```powershell
./scripts/Build-Windows.ps1
./scripts/Build-Installer.ps1 -SkipAppBuild
# JNI／バインディング生成とチェックを含む Debug APK
./scripts/Build-Android.ps1
# 署名環境変数がなければ未署名の Release APK
./scripts/Build-Android.ps1 -Release
```

成果物は Git 対象外の `dist/` に出力します。`CARGO_TARGET_DIR` に対応しています。SDK は `ANDROID_HOME` または `-SdkRoot` で指定できます。署名と監査については[リリース手順](docs/RELEASING.md)を参照してください。秘密鍵、ローカル SDK 設定、キャッシュ、過去のプロトタイプ、テスト結果、バイナリはソースリポジトリに含めません。

## 開発とテスト

```powershell
python scripts/generate_locales.py --check
python scripts/check_project.py
cargo fmt --all -- --check
cargo test --locked -p vault-core -p hexa-i18n
# Windows
cargo test --locked -p hexa --release --features ui-review
# Android のネイティブライブラリとバインディングを先に生成
./apps/android/gradlew.bat -p ./apps/android :app:testDebugUnitTest :app:lintDebug :app:lintRelease
```

翻訳は `locales/` の 3 つの JSON を編集し、`python scripts/generate_locales.py` で生成します。キーとプレースホルダーは検証され、Rust テーブルと Android リソースが生成されます。テストには[公開の架空データ](tests/fixtures/README.md)だけを使用してください。

GitHub CI は言語・プロジェクト検証、Rust コアテスト、Windows ビルド、未署名 Android Release のビルドと lint を行う設定です。署名鍵や公開権限は設定していません。CI 成功は独立したセキュリティ監査や、実機での全機能確認を意味しません。

詳しい構成は[英語 README](README.md)、[アーキテクチャ](docs/ARCHITECTURE.md)、[ファイル形式](docs/format-v1.md)を参照してください。

## セキュリティ・貢献・ライセンス

v1 は Argon2id と XChaCha20-Poly1305 を使用し、メタデータを認証して解析コストを制限します。独立したセキュリティ監査は未実施です。Root／管理者権限、悪意のある入力方式、プロセスメモリ読み取りなどは保護範囲外です。クリップボード消去や画面キャプチャ制限は OS に依存し、特権ソフトウェアを防ぐ保証ではありません。OS や他のソフトウェアによる通信・クラウド同期も制御できません。

貢献は [CONTRIBUTING.md](CONTRIBUTING.md)、脆弱性の非公開報告は [SECURITY.md](SECURITY.md)をご確認ください。Hexa の独自コードは [MIT](LICENSE)、依存ソフトウェアは各自のライセンスに従います。[第三者ライセンス](THIRD_PARTY_NOTICES.md)も参照してください。
