# Contributing

KULMS+ Android WebView への貢献を歓迎します。

## 開発環境のセットアップ

1. リポジトリをフォーク & クローン
   ```bash
   git clone https://github.com/<your-username>/kulms-android-webview.git
   ```
2. 拡張機能リポジトリもクローン（同じ親ディレクトリに配置）
   ```bash
   git clone --branch extension-v1.22.0 https://github.com/Radian0523/kulms-extension.git
   ```
3. Rust の Android targets と `cargo-ndk` を導入
   ```bash
   rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
   cargo install cargo-ndk --locked
   ```
4. JDK 17 と Android SDK 36 / NDK 27 を設定
5. 実機またはエミュレータでビルド・実行（API 26+）
   ```bash
   ./gradlew assembleDebug
   ```
6. 初回起動時に SSO でログインして動作確認

## プロジェクト構成

```
src/
  app.rs             # 画面遷移・ログイン・設定・コマンド処理
  ui.rs              # ログイン / 設定画面の HTML 生成
  totp.rs            # TOTP / otpauth URI
  notifications.rs   # 通知・ショートカット計画
  platform.rs        # JNI 境界
  lib.rs             # Native メソッド
app/src/main/java/
  MainActivity.java  # WebView シェル
  Platform.java      # SharedPreferences / HTTP / Keystore 境界
  SecureStore.java   # AES/GCM 暗号化
  notification/      # AlarmManager / Notification / Receiver
  FileHelper.java    # ダウンロードとファイル表示
  QRCodeScannerActivity.java # CameraX + ML Kit
```

### アーキテクチャのポイント

- アプリの状態・画面・ロジックは Rust が所有する
- Android の Activity / WebView / Intent などは Java の薄いアダプタだけに残す
- WebView で LMS を表示し、`kulms-shim.js` で `chrome.storage` API をエミュレート
- 拡張機能のスクリプトを `assets` からページ完了時に注入
- Rust が通知候補を計算し、Java が AlarmManager で登録する
- JNI の境界では HTTPS の allowlist と数値 callback ID を検証する

## コーディング規約

- アプリケーションロジックは Rust に置く
- Java は Android API との接続だけに使う
- 外部依存は最小限に
- 機密情報をログや JavaScript 文字列へ直接埋め込まない
- Rust の変更は `cargo test --lib` と `cargo fmt` を通す

## Pull Request の流れ

1. `main` から作業ブランチを作成
2. 変更を実装し、Android Studio でビルドが通ることを確認
3. コミットメッセージは変更内容を日本語で簡潔に記述
4. Pull Request を作成し、変更内容を説明

## Issue

- バグ報告・機能リクエストは [Issue テンプレート](https://github.com/Radian0523/kulms-android-webview/issues/new/choose) を使用してください
- フィードバックフォーム: [Google Forms](https://docs.google.com/forms/d/e/1FAIpQLScLn4G2IF1w0-QOWPKZ7R1LXjOq7OocYUmGJLoNA6JBuA20EA/viewform)
