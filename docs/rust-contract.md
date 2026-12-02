# Rust / Android bridge contract

The Android project keeps only JVM glue required by Android framework APIs. Application state, UI markup, TOTP, extension storage, login state, notification planning and shortcut planning live in Rust.

## Native library

- Cargo package: `kulms-core`
- Library: `libkulms_rust.so`
- Java class: `com.radian0523.kulms_plus_for_android.RustBridge`
- All exported functions return UTF-8 JSON unless documented otherwise.
- JNI names escape package underscores as `_1`, e.g. `kulms_1plus_1for_1android`.

## Java native methods

```java
public static native void initialize(Context context);
public static native String renderUi();
public static native String uiAction(String json);
public static native String webEvent(String json);
public static native String storageRequest(String json);
public static native String onAlarm(String json);
public static native String onBoot();
public static native String backgroundSync();
public static native String onQr(String value);
public static native String onTargetUrl(String url);
```

`renderUi()` returns a complete HTML document. Other methods return a command object.

## Common command object

Unknown fields must be ignored by Java. Known fields:

```json
{
  "screen": "ui|lms",
  "url": "https://...",
  "reloadUi": true,
  "toast": "message",
  "clearData": true,
  "scanQr": true,
  "openUrl": "https://...",
  "openFile": "https://...",
  "scripts": ["javascript"],
  "probeLogin": true,
  "callback": "javascript",
  "alarms": [],
  "notifications": [],
  "shortcuts": [],
  "cancelAlarmIds": [],
  "syncEnabled": true,
  "syncIntervalMinutes": 30,
  "openNotificationSettings": false,
  "openExactAlarmSettings": false,
  "openBatteryOptimizationSettings": false,
  "openAppDetailsSettings": false
}
```

Alarm item:

```json
{"id": 123, "title": "...", "body": "...", "triggerAt": 1760000000000, "url": "...",
 "deadline": 1760000000000, "assignmentName": "...", "courseName": "..."}
```

Notification item:

```json
{"id": 123, "title": "...", "body": "...", "url": "..."}
```

Shortcut item:

```json
{"id": "assignment-1", "label": "...", "longLabel": "...", "url": "..."}
```

## UI actions

`uiAction` accepts:

- `{"action":"startup"}`
- `{"action":"login","username":"...","password":"...","savePassword":true}`
- `{"action":"webLogin"}`
- `{"action":"settings"}`
- `{"action":"back"}`
- `{"action":"logout"}`
- `{"action":"saveTotp","secret":"..."}`
- `{"action":"deleteTotp"}`
- `{"action":"scanQr"}`
- `{"action":"showTotp"}`
- `{"action":"toggleNew","enabled":true}`
- `{"action":"toggleBackgroundSync","enabled":false}`
- `{"action":"setSyncInterval","minutes":60}`
- `{"action":"addOffset","minutes":60}`
- `{"action":"removeOffset","minutes":60}`
- `{"action":"openGithub"}`
- `{"action":"openNotificationSettings"}`
- `{"action":"openExactAlarmSettings"}`
- `{"action":"openBatteryOptimizationSettings"}`
- `{"action":"openAppDetailsSettings"}`
- `{"action":"showLogin"}`

## WebView events

`webEvent` accepts:

- `{"type":"pageStarted","url":"..."}`
- `{"type":"pageFinished","url":"..."}`
- `{"type":"openFile","url":"..."}`
- `{"type":"loginState","state":"otp|error|unknown","message":"..."}`

## Storage bridge

Input is the existing `Android.kulmsStorageRequest` JSON protocol: `get`, `set`, `remove`, `clear`, `nativeFetch`. Rust validates numeric callback IDs and returns a safe `callback` JavaScript command. `nativeFetch` is restricted to an HTTPS host allowlist.

## Platform helpers called from Rust through JNI

Java class `com.radian0523.kulms_plus_for_android.Platform` provides generic storage, Android Keystore, asset, network, version and toast helpers. `SecureStore` preserves the existing `kulms_credentials` preference keys, `kulms_credential_key` alias and AES/GCM + Base64 format.

## Android shell / platform-agent integration (Java 8)

The Java shell calls the following helpers in the application package. These signatures are the proposed cross-agent contract; implementations may add overloads, but these entry points should remain available:

```java
Platform.toast(Context context, String message);

com.radian0523.kulms_plus_for_android.notification.NotificationAdapter.createChannel(Context context);
com.radian0523.kulms_plus_for_android.notification.NotificationAdapter.apply(Context context, JSONObject command);
// apply consumes alarms, notifications, shortcuts and cancelAlarmIds together.

FileHelper.openFile(Context context, String url);
FileHelper.downloadAndOpen(Context context, String url, String userAgent,
                           String contentDisposition, String mimeType);
// FileHelper owns its background download, cache-file naming and chooser/FileViewer handoff.

QRCodeScannerActivity // manifest entry owned by the QR/manifest agent
// MainActivity starts it with startActivityForResult. On RESULT_OK it reads
// getStringExtra("value") and passes the unchanged value to RustBridge.onQr.
// The value may be an otpauth:// URI or a Base32 TOTP secret.
```

- `MainActivity` extends `android.app.Activity` and creates all views programmatically. The UI WebView is exposed as `AndroidUi`; the LMS WebView is exposed as `Android`.
- `MainActivity.executeCommand(String)` executes the common command JSON and ignores unknown fields. It can be called from any thread.
- In the `pageFinished` callback, `ContentScriptInjector.injectAll` runs before any callback/probe JavaScript returned with that event is evaluated.
- `probeLogin` uses the existing `login.cgi` DOM checks and emits `{"type":"loginState","state":"otp|error|unknown","message":"..."}`.
- `KULMSApplication.java` is the successor to `KULMSApplication.kt`; the Kotlin source is retained for reference while the migration is in progress.

