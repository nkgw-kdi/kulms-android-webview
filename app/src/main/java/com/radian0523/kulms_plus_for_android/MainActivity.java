package com.radian0523.kulms_plus_for_android;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.provider.Settings;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.CookieManager;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.webkit.WebResourceRequest;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsControllerCompat;

import com.radian0523.kulms_plus_for_android.background.BackgroundScheduler;
import com.radian0523.kulms_plus_for_android.notification.NotificationAdapter;

import org.json.JSONException;
import org.json.JSONObject;
import org.json.JSONTokener;

import java.util.ArrayList;
import java.util.List;

/**
 * Java-only Android shell. Rust owns application state and UI markup; this
 * activity owns the two WebViews, platform commands and WebView lifecycle.
 */
@SuppressLint("SetJavaScriptEnabled")
public final class MainActivity extends Activity {
    public static final String BASE_URL = "https://lms.gakusei.kyoto-u.ac.jp";
    private static final String UI_BASE_URL = "https://kulms.invalid/";
    private static final String TAG = "MainActivity";

    private static final int REQUEST_NOTIFICATIONS = 1001;
    private static final int REQUEST_SCAN_QR = 1002;
    private static final int REQUEST_WEB_FILE = 1003;
    private static final String QR_RESULT_EXTRA = "value";

    // Ported from WebViewManager.checkLoginCgiState(). The result is converted
    // into a {"type":"loginState",...} webEvent below.
    private static final String PROBE_LOGIN_JS = "(function(){"
            + "try{"
            + "var otpSend=document.getElementById('otp_send_button');"
            + "var dusername=document.getElementById('dusername_area');"
            + "var usernameInput=document.getElementById('username_input');"
            + "var passwordInput=document.getElementById('password_input');"
            + "var commentEl=document.getElementById('comment');"
            + "var otpVisible=false;"
            + "if(otpSend&&otpSend.style.display!=='none')otpVisible=true;"
            + "if(dusername&&dusername.children.length>0)otpVisible=true;"
            + "if(passwordInput&&(!usernameInput||usernameInput.offsetParent===null"
            + "||usernameInput.type==='hidden'||usernameInput.style.display==='none')){"
            + "otpVisible=true;}"
            + "if(otpVisible)return JSON.stringify({type:'otp'});"
            + "var msg='';"
            + "if(commentEl){var t=(commentEl.innerText||commentEl.textContent||'').trim();"
            + "if(t&&t.length>1)msg=t;}"
            + "if(msg)return JSON.stringify({type:'error',message:msg});"
            + "return JSON.stringify({type:'unknown'});"
            + "}catch(e){return JSON.stringify({type:'unknown'});}"
            + "})();";

    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final List<WebView> temporaryWebViews = new ArrayList<>();

    private LinearLayout root;
    private View toolbar;
    private FrameLayout webContainer;
    private WebView uiWebView;
    private WebView lmsWebView;
    private StorageBridge storageBridge;
    private Button backButton;
    private Button forwardButton;
    private String currentScreen = "ui";
    private boolean reloadUiOnResume;
    private ValueCallback<Uri[]> filePathCallback;
    private OnBackInvokedCallback platformBackCallback;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        requestNotificationPermission();
        buildViews();
        applySystemBarColors();

        loadUi();
        showScreen("ui");
        performUiAction("startup");
        handleTargetUrl(getIntent());
        registerBackCallback();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleTargetUrl(intent);
    }

    @Override
    protected void onResume() {
        super.onResume();
        uiWebView.onResume();
        lmsWebView.onResume();
        applySystemBarColors();
        updateNavigationButtons();
        if (reloadUiOnResume && "ui".equals(currentScreen)) {
            reloadUiOnResume = false;
            loadUi();
        }
    }

    @Override
    protected void onPause() {
        saveSessionCookie();
        uiWebView.onPause();
        lmsWebView.onPause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (platformBackCallback != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(platformBackCallback);
            platformBackCallback = null;
        }
        if (filePathCallback != null) {
            filePathCallback.onReceiveValue(null);
            filePathCallback = null;
        }
        destroyTemporaryWebViews();
        uiWebView.removeJavascriptInterface("AndroidUi");
        lmsWebView.removeJavascriptInterface("Android");
        detachAndDestroy(uiWebView);
        detachAndDestroy(lmsWebView);
        super.onDestroy();
    }

    @Deprecated
    @Override
    public void onBackPressed() {
        handleBack();
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQUEST_SCAN_QR) {
            if (resultCode == RESULT_OK && data != null) {
                String value = data.getStringExtra(QR_RESULT_EXTRA);
                if (value != null && !value.isEmpty()) {
                    executeCommand(RustBridge.onQr(value));
                }
            }
            return;
        }
        if (requestCode == REQUEST_WEB_FILE && filePathCallback != null) {
            ValueCallback<Uri[]> callback = filePathCallback;
            filePathCallback = null;
            callback.onReceiveValue(extractSelectedUris(resultCode, data));
        }
    }

    /** Executes a common Rust command object. Safe to call from any thread. */
    public final void executeCommand(final String commandJson) {
        if (commandJson == null || commandJson.trim().isEmpty()) {
            return;
        }
        if (Looper.myLooper() != Looper.getMainLooper()) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    executeCommand(commandJson);
                }
            });
            return;
        }
        if (isDestroyed()) {
            return;
        }
        try {
            executeCommand(new JSONObject(commandJson));
        } catch (JSONException error) {
            Log.e(TAG, "Invalid command JSON", error);
        }
    }

    private void executeCommand(JSONObject command) {
        try {
            if (command.optBoolean("clearData", false)) {
                clearWebData();
            }

            String screen = command.optString("screen", "");
            if ("ui".equals(screen) || "lms".equals(screen)) {
                showScreen(screen);
            }

            String url = command.optString("url", "");
            if (!url.isEmpty() && !"ui".equals(screen)) {
                if (screen.isEmpty()) {
                    showScreen("lms");
                }
                lmsWebView.loadUrl(url);
            }

            if (command.optBoolean("reloadUi", false)) {
                loadUi();
            }

            String openFile = command.optString("openFile", "");
            if (!openFile.isEmpty()) {
                FileHelper.openFile(this, openFile);
            }

            String openUrl = command.optString("openUrl", "");
            if (!openUrl.isEmpty()) {
                openExternalUrl(openUrl);
            }

            if (command.optBoolean("scanQr", false)) {
                scanQr();
            }

            executeScripts(command.optJSONArray("scripts"));
            if (command.optBoolean("probeLogin", false)) {
                probeLogin();
            }

            String callback = command.optString("callback", "");
            if (!callback.isEmpty()) {
                evaluateLmsScript(callback);
            }

            // One adapter owns alarms, notifications, shortcuts and stale IDs.
            NotificationAdapter.apply(getApplicationContext(), command);

            if (command.has("syncEnabled") || command.has("syncIntervalMinutes")) {
                // Rust has already persisted the new values.
                BackgroundScheduler.schedule(this);
            }

            if (command.optBoolean("openNotificationSettings", false)) {
                openNotificationSettings();
            }
            if (command.optBoolean("openExactAlarmSettings", false)) {
                openExactAlarmSettings();
            }
            if (command.optBoolean("openBatteryOptimizationSettings", false)) {
                openBatteryOptimizationSettings();
            }
            if (command.optBoolean("openAppDetailsSettings", false)) {
                openAppDetailsSettings();
            }

            String toast = command.optString("toast", "");
            if (!toast.isEmpty()) {
                Platform.toast(this, toast);
            }
        } catch (RuntimeException error) {
            Log.e(TAG, "Failed to execute Rust command", error);
        }
    }

    private void applySystemBarColors() {
        boolean dark = (getResources().getConfiguration().uiMode
                & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        int color = getColor(dark ? R.color.surface_dark : R.color.surface_light);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
        getWindow().setStatusBarColor(color);
        getWindow().setNavigationBarColor(color);
        WindowInsetsControllerCompat controller = WindowCompat.getInsetsController(
                getWindow(), getWindow().getDecorView()
        );
        controller.setAppearanceLightStatusBars(!dark);
        controller.setAppearanceLightNavigationBars(!dark);
        if (root != null) {
            root.setBackgroundColor(color);
        }
        if (uiWebView != null) {
            uiWebView.setBackgroundColor(color);
        }
    }

    private void buildViews() {
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.WHITE);
        root.setFitsSystemWindows(true);
        root.setLayoutParams(new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        toolbar = buildToolbar();
        root.addView(toolbar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(56)));

        webContainer = new FrameLayout(this);
        root.addView(webContainer, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));

        uiWebView = buildUiWebView();
        lmsWebView = buildLmsWebView();
        webContainer.addView(uiWebView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        webContainer.addView(lmsWebView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        setContentView(root);
    }

    private View buildToolbar() {
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackgroundColor(0xFF263238);
        bar.setElevation(dp(4));

        TextView title = new TextView(this);
        title.setText(R.string.app_name);
        title.setTextColor(Color.WHITE);
        title.setTextSize(20);
        title.setGravity(Gravity.CENTER_VERTICAL);
        bar.addView(title, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1));

        backButton = buildToolbarButton("←", getString(R.string.go_back));
        forwardButton = buildToolbarButton("→", getString(R.string.go_forward));
        Button reloadButton = buildToolbarButton("↻", getString(R.string.reload));
        Button settingsButton = buildToolbarButton(getString(R.string.settings_title),
                getString(R.string.settings_title));

        backButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                if (lmsWebView.canGoBack()) {
                    lmsWebView.goBack();
                }
            }
        });
        forwardButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                if (lmsWebView.canGoForward()) {
                    lmsWebView.goForward();
                }
            }
        });
        reloadButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                lmsWebView.reload();
            }
        });
        settingsButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                performUiAction("settings");
            }
        });

        bar.addView(backButton);
        bar.addView(forwardButton);
        bar.addView(reloadButton);
        bar.addView(settingsButton);
        return bar;
    }

    private Button buildToolbarButton(String text, String description) {
        Button button = new Button(this);
        button.setText(text);
        button.setContentDescription(description);
        button.setAllCaps(false);
        button.setTextColor(Color.WHITE);
        button.setMinWidth(dp(48));
        button.setMinimumWidth(dp(48));
        button.setPadding(dp(8), 0, dp(8), 0);
        button.setBackgroundColor(Color.TRANSPARENT);
        return button;
    }

    private WebView buildUiWebView() {
        WebView webView = new WebView(this);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        webView.setBackgroundColor(Color.WHITE);
        webView.addJavascriptInterface(new UiBridge(new UiBridge.Listener() {
            @Override
            public void onUiAction(String json) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        if (!isDestroyed() && !isFinishing()) {
                            executeCommand(RustBridge.uiAction(json));
                        }
                    }
                });
            }
        }), "AndroidUi");
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                return blockUiNavigation(request.getUrl().toString(), request.isForMainFrame());
            }

            @Deprecated
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, String url) {
                return blockUiNavigation(url, true);
            }
        });
        return webView;
    }

    private boolean blockUiNavigation(String url, boolean mainFrame) {
        if (!mainFrame || url == null) {
            return false;
        }
        Uri uri = Uri.parse(url);
        String scheme = uri.getScheme();
        if ("https".equalsIgnoreCase(scheme) || "http".equalsIgnoreCase(scheme)) {
            openExternalUrl(url);
            return true;
        }
        return false;
    }

    private WebView buildLmsWebView() {
        WebView webView = new WebView(this);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setSupportZoom(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        settings.setLoadWithOverviewMode(true);
        settings.setUseWideViewPort(true);
        settings.setSupportMultipleWindows(true);
        settings.setJavaScriptCanOpenWindowsAutomatically(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);

        storageBridge = new StorageBridge(new StorageBridge.Listener() {
            @Override
            public void onStorageRequest(String json) {
                if (isDestroyed() || isFinishing()) {
                    return;
                }
                // Keep nativeFetch off the UI thread. Only the returned command
                // is marshalled back to the main thread.
                final String response = RustBridge.storageRequest(json);
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        executeCommand(response);
                    }
                });
            }
        });
        webView.addJavascriptInterface(storageBridge, "Android");
        webView.setWebViewClient(new LmsWebViewClient());
        webView.setWebChromeClient(new LmsChromeClient());
        webView.setDownloadListener(new android.webkit.DownloadListener() {
            @Override
            public void onDownloadStart(String url, String userAgent, String contentDisposition,
                                        String mimeType, long contentLength) {
                FileHelper.downloadAndOpen(MainActivity.this, url, userAgent,
                        contentDisposition, mimeType);
            }
        });

        CookieManager cookies = CookieManager.getInstance();
        cookies.setAcceptCookie(true);
        cookies.setAcceptThirdPartyCookies(webView, true);
        return webView;
    }

    private void loadUi() {
        String html = RustBridge.renderUi();
        if (html == null) {
            html = "<!doctype html><html><body><p>UI could not be rendered.</p></body></html>";
        }
        uiWebView.loadDataWithBaseURL(UI_BASE_URL, html, "text/html", "UTF-8", null);
    }

    private void showScreen(String screen) {
        boolean lms = "lms".equals(screen);
        currentScreen = lms ? "lms" : "ui";
        uiWebView.setVisibility(lms ? View.GONE : View.VISIBLE);
        lmsWebView.setVisibility(lms ? View.VISIBLE : View.GONE);
        toolbar.setVisibility(lms ? View.VISIBLE : View.GONE);
        updateNavigationButtons();
    }

    private void clearWebData() {
        SessionCookies.clear(this);
        WebStorage.getInstance().deleteAllData();
        CookieManager cookies = CookieManager.getInstance();
        cookies.removeAllCookies(null);
        cookies.flush();
        uiWebView.clearCache(true);
        uiWebView.clearHistory();
        lmsWebView.clearCache(true);
        lmsWebView.clearHistory();
        java.io.File[] cachedFiles = getCacheDir().listFiles();
        if (cachedFiles != null) {
            for (java.io.File file : cachedFiles) {
                // Best-effort cleanup, matching the old WebViewManager behavior.
                //noinspection ResultOfMethodCallIgnored
                file.delete();
            }
        }
    }

    private void openNotificationSettings() {
        Intent intent = new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS);
        intent.putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName());
        openSettingsIntent(intent);
    }

    private void openExactAlarmSettings() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            Intent intent = new Intent(
                    Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM,
                    Uri.parse("package:" + getPackageName())
            );
            openSettingsIntent(intent);
        } else {
            openAppDetailsSettings();
        }
    }

    private void openBatteryOptimizationSettings() {
        Intent request = new Intent(
                Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
                Uri.parse("package:" + getPackageName())
        );
        reloadUiOnResume = true;
        try {
            startActivity(request);
            return;
        } catch (ActivityNotFoundException | SecurityException error) {
            Log.w(TAG, "Direct battery exemption request unavailable", error);
        }
        Intent list = new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS);
        openSettingsIntent(list);
    }

    private void openAppDetailsSettings() {
        Intent intent = new Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.parse("package:" + getPackageName())
        );
        openSettingsIntent(intent);
    }

    private void openSettingsIntent(Intent intent) {
        reloadUiOnResume = true;
        try {
            startActivity(intent);
        } catch (ActivityNotFoundException | SecurityException error) {
            Log.w(TAG, "Unable to open settings screen", error);
            if (!Settings.ACTION_APPLICATION_DETAILS_SETTINGS.equals(intent.getAction())) {
                openAppDetailsSettings();
            }
        }
    }

    private void openExternalUrl(String url) {
        Uri uri = Uri.parse(url);
        String scheme = uri.getScheme();
        if (!"https".equalsIgnoreCase(scheme) && !"http".equalsIgnoreCase(scheme)) {
            Platform.toast(this, "Unsupported URL");
            return;
        }
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, uri));
        } catch (ActivityNotFoundException error) {
            Platform.toast(this, "No app can open this URL");
        }
    }

    private void scanQr() {
        try {
            startActivityForResult(new Intent(this, QRCodeScannerActivity.class), REQUEST_SCAN_QR);
        } catch (ActivityNotFoundException error) {
            Platform.toast(this, "QR scanner is unavailable");
        }
    }

    private void executeScripts(org.json.JSONArray scripts) {
        if (scripts == null) {
            return;
        }
        for (int i = 0; i < scripts.length(); i++) {
            String script = scripts.optString(i, "");
            if (!script.isEmpty()) {
                evaluateLmsScript(script);
            }
        }
    }

    private void evaluateLmsScript(String script) {
        if (!isDestroyed() && !isFinishing()) {
            lmsWebView.evaluateJavascript(script, null);
        }
    }

    private void probeLogin() {
        lmsWebView.evaluateJavascript(PROBE_LOGIN_JS, new ValueCallback<String>() {
            @Override
            public void onReceiveValue(String raw) {
                reportLoginState(raw);
            }
        });
    }

    private void reportLoginState(String raw) {
        String state = "unknown";
        String message = "";
        try {
            String payload = raw == null ? "" : raw.trim();
            if (!payload.isEmpty()) {
                Object decoded = new JSONTokener(payload).nextValue();
                if (decoded instanceof String) {
                    payload = (String) decoded;
                }
                JSONObject result = new JSONObject(payload);
                String type = result.optString("type", "unknown");
                if ("otp".equals(type) || "error".equals(type)) {
                    state = type;
                }
                message = result.optString("message", "");
            }
        } catch (JSONException | RuntimeException error) {
            Log.w(TAG, "Could not parse login probe result", error);
        }

        try {
            JSONObject event = new JSONObject();
            event.put("type", "loginState");
            event.put("state", state);
            if (!message.isEmpty()) {
                event.put("message", message);
            }
            executeCommand(RustBridge.webEvent(event.toString()));
        } catch (JSONException error) {
            Log.e(TAG, "Could not create loginState event", error);
        }
    }

    private void executeWebEvent(String type, String url, String message) {
        try {
            JSONObject event = new JSONObject();
            event.put("type", type);
            event.put("url", url);
            if (message != null && !message.isEmpty()) {
                event.put("message", message);
            }
            executeCommand(RustBridge.webEvent(event.toString()));
        } catch (JSONException error) {
            Log.e(TAG, "Could not create WebView event", error);
        }
    }

    private String requestUiAction(String action) {
        try {
            JSONObject json = new JSONObject();
            json.put("action", action);
            return RustBridge.uiAction(json.toString());
        } catch (JSONException error) {
            throw new IllegalStateException(error);
        }
    }

    private void performUiAction(String action) {
        executeCommand(requestUiAction(action));
    }

    private void handleTargetUrl(Intent intent) {
        if (intent == null) {
            return;
        }
        String url = intent.getStringExtra("targetUrl");
        if (url != null && !url.isEmpty()) {
            executeCommand(RustBridge.onTargetUrl(url));
        }
    }

    private void registerBackCallback() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            return;
        }
        platformBackCallback = new OnBackInvokedCallback() {
            @Override
            public void onBackInvoked() {
                handleBack();
            }
        };
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, platformBackCallback);
    }

    private void handleBack() {
        if ("lms".equals(currentScreen) && lmsWebView.canGoBack()) {
            lmsWebView.goBack();
            return;
        }
        String command = requestUiAction("back");
        executeCommand(command);
        if (isNoOpCommand(command)) {
            finish();
        }
    }

    private static boolean isNoOpCommand(String command) {
        if (command == null || command.trim().isEmpty()) {
            return true;
        }
        try {
            return new JSONObject(command).length() == 0;
        } catch (JSONException error) {
            return false;
        }
    }

    private void updateNavigationButtons() {
        if (backButton == null || forwardButton == null) {
            return;
        }
        boolean back = lmsWebView != null && lmsWebView.canGoBack();
        boolean forward = lmsWebView != null && lmsWebView.canGoForward();
        backButton.setEnabled(back);
        forwardButton.setEnabled(forward);
        backButton.setAlpha(back ? 1.0f : 0.4f);
        forwardButton.setAlpha(forward ? 1.0f : 0.4f);
    }

    private void requestNotificationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            reloadUiOnResume = true;
            requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS},
                    REQUEST_NOTIFICATIONS);
        }
    }

    private Uri[] extractSelectedUris(int resultCode, Intent data) {
        if (resultCode != RESULT_OK || data == null) {
            return null;
        }
        List<Uri> uris = new ArrayList<>();
        ClipData clipData = data.getClipData();
        if (clipData != null) {
            for (int i = 0; i < clipData.getItemCount(); i++) {
                ClipData.Item item = clipData.getItemAt(i);
                if (item != null && item.getUri() != null) {
                    uris.add(item.getUri());
                }
            }
        } else if (data.getData() != null) {
            uris.add(data.getData());
        }
        return uris.isEmpty() ? null : uris.toArray(new Uri[uris.size()]);
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private void detachAndDestroy(WebView webView) {
        ViewGroup parent = (ViewGroup) webView.getParent();
        if (parent != null) {
            parent.removeView(webView);
        }
        webView.destroy();
    }

    private void destroyTemporaryWebViews() {
        for (int i = temporaryWebViews.size() - 1; i >= 0; i--) {
            destroyTemporaryWebView(temporaryWebViews.get(i));
        }
    }

    private void destroyTemporaryWebView(WebView webView) {
        temporaryWebViews.remove(webView);
        ViewGroup parent = (ViewGroup) webView.getParent();
        if (parent != null) {
            parent.removeView(webView);
        }
        webView.destroy();
    }

    private final class LmsWebViewClient extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            return handleLmsNavigation(request.getUrl().toString(), request.isForMainFrame());
        }

        @Deprecated
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, String url) {
            return handleLmsNavigation(url, true);
        }

        @Override
        public void onPageStarted(WebView view, String url, Bitmap favicon) {
            super.onPageStarted(view, url, favicon);
            if (view == lmsWebView && url != null) {
                // Restrict the native storage bridge to the LMS origin so SSO
                // pages cannot read assignment data or call nativeFetch.
                if (isLmsUrl(url) && storageBridge != null) {
                    view.addJavascriptInterface(storageBridge, "Android");
                } else {
                    view.removeJavascriptInterface("Android");
                }
                updateNavigationButtons();
                executeWebEvent("pageStarted", url, "");
            }
        }

        @Override
        public void onPageFinished(WebView view, String url) {
            super.onPageFinished(view, url);
            if (view != lmsWebView || url == null) {
                return;
            }
            // Cache the refreshed session for the non-WebView background job.
            saveSessionCookie();
            // Install the shim before any callback/probe command from the
            // pageFinished event can run in this document.
            ContentScriptInjector.injectAll(view, url);
            executeWebEvent("pageFinished", url, "");
            updateNavigationButtons();
        }

        private boolean handleLmsNavigation(String url, boolean mainFrame) {
            if (mainFrame && url != null && url.startsWith(BASE_URL + "/access/")) {
                executeWebEvent("openFile", url, "");
                return true;
            }
            return false;
        }
    }

    private final class LmsChromeClient extends WebChromeClient {
        @Override
        public void onProgressChanged(WebView view, int newProgress) {
            super.onProgressChanged(view, newProgress);
            if (view == lmsWebView) {
                updateNavigationButtons();
            }
        }

        @Override
        public boolean onCreateWindow(WebView view, boolean isDialog, boolean isUserGesture,
                                      Message resultMsg) {
            if (resultMsg == null || !(resultMsg.obj instanceof WebView.WebViewTransport)) {
                return false;
            }
            final WebView tempWebView = new WebView(MainActivity.this);
            temporaryWebViews.add(tempWebView);
            tempWebView.getSettings().setJavaScriptEnabled(true);
            tempWebView.getSettings().setDomStorageEnabled(true);
            tempWebView.setWebViewClient(new WebViewClient() {
                @Override
                public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                    return captureTemporaryUrl(tempWebView, request.getUrl().toString());
                }

                @Deprecated
                @Override
                public boolean shouldOverrideUrlLoading(WebView view, String url) {
                    return captureTemporaryUrl(tempWebView, url);
                }

                @Override
                public void onPageFinished(WebView view, String url) {
                    super.onPageFinished(view, url);
                    if (captureTemporaryUrl(tempWebView, url)) {
                        return;
                    }
                    mainHandler.post(new Runnable() {
                        @Override
                        public void run() {
                            destroyTemporaryWebView(tempWebView);
                        }
                    });
                }
            });
            WebView.WebViewTransport transport = (WebView.WebViewTransport) resultMsg.obj;
            transport.setWebView(tempWebView);
            resultMsg.sendToTarget();
            return true;
        }

        @Override
        public boolean onShowFileChooser(WebView webView, ValueCallback<Uri[]> callback,
                                         FileChooserParams params) {
            if (filePathCallback != null) {
                filePathCallback.onReceiveValue(null);
            }
            filePathCallback = callback;
            Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            if (params != null) {
                String[] acceptTypes = params.getAcceptTypes();
                if (acceptTypes != null && acceptTypes.length > 0) {
                    intent.setType(acceptTypes[0]);
                    if (acceptTypes.length > 1) {
                        intent.putExtra(Intent.EXTRA_MIME_TYPES, acceptTypes);
                    }
                }
            }
            try {
                startActivityForResult(Intent.createChooser(intent, "ファイルを選択"), REQUEST_WEB_FILE);
                return true;
            } catch (ActivityNotFoundException error) {
                filePathCallback = null;
                callback.onReceiveValue(null);
                return false;
            }
        }
    }

    private void saveSessionCookie() {
        try {
            String cookie = CookieManager.getInstance().getCookie(BASE_URL);
            if (cookie != null && !cookie.isEmpty()) {
                SessionCookies.save(this, cookie);
            }
        } catch (RuntimeException error) {
            Log.w(TAG, "Unable to read the WebView session cookie", error);
        }
    }

    private static boolean isLmsUrl(String url) {
        if (url == null) {
            return false;
        }
        Uri uri = Uri.parse(url);
        return "https".equalsIgnoreCase(uri.getScheme())
                && "lms.gakusei.kyoto-u.ac.jp".equalsIgnoreCase(uri.getHost());
    }

    private boolean captureTemporaryUrl(WebView tempWebView, String url) {
        if (url == null || url.isEmpty() || "about:blank".equals(url)) {
            return false;
        }
        try {
            executeWebEvent("openFile", url, "");
            return true;
        } finally {
            mainHandler.post(new Runnable() {
                @Override
                public void run() {
                    destroyTemporaryWebView(tempWebView);
                }
            });
        }
    }
}
