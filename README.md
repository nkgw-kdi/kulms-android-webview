# KULMS+ for Android (Rust)

京都大学の学習支援システム (KULMS) を拡張する Android アプリです。WebView ベースで [kulms-extension](https://github.com/Radian0523/kulms-extension) の機能をネイティブアプリとして提供します。

## 構成

アプリケーションの画面・状態管理・認証フロー・TOTP・設定・通知計画・拡張機能ストレージは **Rust** で実装しています。Android の Intent、Activity、WebView、Keystore、AlarmManager、CameraX など、Java/Kotlin API でしか利用できない部分だけを薄い Java 層に残しています。

```text
Rust core (src/)
  ├─ app.rs          ログイン状態・画面遷移・コマンド処理
  ├─ ui.rs           ログイン / 設定画面の HTML・CSS・操作
  ├─ totp.rs         RFC 6238 TOTP / otpauth URI
  ├─ notifications.rs 課題・通知・ショートカット計画
  ├─ platform.rs     JNI 経由の Android 境界
  └─ lib.rs          Native メソッド
             ↕ JNI
Java Android shell (app/src/main/java/)
  ├─ MainActivity / RustBridge
  ├─ Platform / SecureStore
  ├─ WebView bridge / content script injection
  ├─ AlarmManager / Notification / Shortcut
  ├─ JobScheduler :sync process
  ├─ FileViewer / QR scanner
  └─ BroadcastReceiver
             ↕
kulms-extension (assets)
```

Kotlin / Jetpack Compose は使用していません。WebView 内の拡張機能スクリプトは、LMS の DOM を操作するため引き続き JavaScript です。

## バックグラウンド動作

常駐サービスやフォアグラウンドサービスは使用しません。

- 締切通知は `AlarmManager` と `NotificationReceiver` が担当し、アプリ未起動でも発火します。
- 新しい課題の確認は `JobScheduler` の定期ジョブで行います。初期値は30分間隔で、設定画面からON/OFFと15分〜24時間の間隔変更ができます。
- ジョブは `:sync` という別プロセスで動き、HTTP 通信と通知計画だけを実行して終了します。WebView / Activity / Compose は読み込みません。
- LMS のセッション Cookie は Android Keystore で暗号化して保存し、同期時だけ復号します。
- セッションがない場合は通信せず、次回のジョブまで待機します。
- セッションが切れていた場合は、24時間に1回だけ再ログイン通知を表示します。
- 設定画面の「通知の信頼性」から、通知権限・正確なアラーム・バッテリー最適化の状態を確認できます。
- 正確なアラームとバッテリー最適化の解除は、ユーザー操作でシステム設定を開く方式です。アプリが自動的に許可を変更することはありません。
- Samsung Galaxy では「アプリ > KULMS+ > バッテリー > 無制限」「スリープ状態のアプリ」「自動起動」も確認するよう案内します。
- Android の省電力制御により、実行時刻は前後します。ユーザーがアプリを強制停止した場合は、次にアプリを開くまでジョブも停止します。

## 機能

- LMS の WebView 表示 + 拡張機能スクリプト注入
- ECS-ID / SPS-ID によるログイン（パスキー / 多要素認証対応）
- TOTP 自動入力（シークレットキーの登録、QR スキャン対応）
- 現在の TOTP コード表示
- 課題の締切通知（通知タイミングの追加・削除、発火時の残り時間を動的表示）
- 新着課題の通知
- アプリ未起動時の定期バックグラウンド同期（ON/OFF・間隔変更可能）
- 通知権限・正確なアラーム・バッテリー最適化の診断と設定導線
- コンパクトなヘッダー・フッター、ライト／ダークテーマ対応
- ホーム画面の動的アプリショートカット
- 端末再起動後の通知自動再スケジュール
- パスワード / TOTP シークレット / セッション Cookie の Android Keystore 暗号化保存
- 設定画面（通知、TOTP、セキュリティ説明、アプリ情報）
- PDF 等のファイル表示・ダウンロード
- `target="_blank"` と `/access/` URL のインターセプト

## ビルド

必要なもの:

- JDK 17
- Android SDK 36 / Build Tools 36
- Android NDK `27.0.12077973`
- Rust stable と Android targets
- `cargo-ndk`

```bash
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add \
  aarch64-linux-android \
  armv7-linux-androideabi \
  i686-linux-android \
  x86_64-linux-android
cargo install cargo-ndk --locked

export JAVA_HOME=/Library/Java/JavaVirtualMachines/temurin-17.jdk/Contents/Home
export ANDROID_HOME="$HOME/Library/Android/sdk"
./gradlew assembleDebug
```

`preBuild` が Rust コアを 4 ABI 向けにビルドし、`app/src/main/jniLibs` に配置します。生成される APK:

```text
app/build/outputs/apk/debug/app-debug.apk
```

拡張機能はビルド時に兄弟ディレクトリ `../kulms-extension` から assets に取り込みます。リリース `android-v2.11.0` と組み合わせる場合は `extension-v1.22.0` を使用します。

## テスト

```bash
cargo test --lib
./gradlew assembleDebug
```

Rust 側には TOTP、通知候補、ショートカット、URL 検証、HTML エスケープの単体テストがあります。

### 配布時の注意

バッテリー最適化の解除は `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` を使用するため、Google Play で配布する場合は利用目的の申告やポリシー確認が必要になる場合があります。診断画面からのユーザー操作時だけ要求し、起動時に自動要求はしません。

## リリース署名

`keystore.properties.example` を `keystore.properties` にコピーし、アップロード鍵の情報を設定してください。`keystore.properties` は Git 管理対象外です。

## ライセンス

MIT
