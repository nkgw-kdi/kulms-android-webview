package com.radian0523.kulms_plus_for_android;

import android.content.Context;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.util.Log;
import android.webkit.WebView;

import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Port of the existing asset/script/locale WebView injector.
 *
 * <p>The shim is installed on every page so SSO pages can safely use the
 * storage protocol. Extension CSS, locale data and content scripts are only
 * installed on the HTTPS LMS origin.</p>
 */
public final class ContentScriptInjector {
    private static final String TAG = "ContentScriptInjector";
    private static final String LMS_HOST = "lms.gakusei.kyoto-u.ac.jp";

    // Keep the same order as the existing WebViewManager implementation.
    private static final String[] SCRIPT_NAMES = {
            "src/settings.js",
            "src/assignments.js",
            "src/submit-detect.js",
            "src/file-drop.js",
            "src/tree-view.js",
            "src/course-name.js",
            "src/course-click.js",
            "src/tool-visibility.js",
            "kulms-textbook-handler.js",
            "src/textbooks.js",
            "src/sidebar-resize.js",
            "src/top-favbar.js"
    };

    private static final Map<String, String> SCRIPT_CACHE = new LinkedHashMap<>();
    private static String shimJs = "";
    private static String cssInjectionJs = "";
    private static String jaMessagesJson = "";
    private static String enMessagesJson = "";
    private static String appVersion = "1.0.0";
    private static boolean initialized;

    private ContentScriptInjector() {
    }

    public static synchronized void init(Context context) {
        if (initialized) {
            return;
        }
        Context appContext = context.getApplicationContext();
        appVersion = loadAppVersion(appContext);
        shimJs = loadAsset(appContext, "kulms-shim.js");

        String css = loadAsset(appContext, "styles.css");
        if (!css.isEmpty()) {
            String escapedCss = css
                    .replace("\\", "\\\\")
                    .replace("`", "\\`")
                    .replace("${", "\\${");
            cssInjectionJs = "(function(){"
                    + "var s=document.createElement('style');"
                    + "s.textContent=`" + escapedCss + "`;"
                    + "(document.head||document.documentElement).appendChild(s);"
                    + "})();";
        }

        // JSON is valid JavaScript, so locale objects can be embedded directly.
        jaMessagesJson = loadAsset(appContext, "_locales/ja/messages.json");
        enMessagesJson = loadAsset(appContext, "_locales/en/messages.json");

        SCRIPT_CACHE.clear();
        for (String name : SCRIPT_NAMES) {
            String content = loadAsset(appContext, name);
            if (!content.isEmpty()) {
                SCRIPT_CACHE.put(name, content);
            }
        }
        initialized = true;
        Log.d(TAG, "ContentScriptInjector: loaded " + SCRIPT_CACHE.size() + " scripts, "
                + "ja=" + jaMessagesJson.length() + "chars, en=" + enMessagesJson.length() + "chars");
    }

    /** Called on the main thread after the LMS WebView finishes a page. */
    public static void injectAll(WebView webView, String url) {
        if (webView == null || url == null) {
            return;
        }

        // Never expose the native storage bridge to the SSO origin. Only LMS
        // pages need the chrome.* shim and the extension scripts.
        if (!isLmsUrl(url)) {
            return;
        }

        evaluateJs(webView, shimJs);
        evaluateJs(webView, "window.__kulmsAppVersion='" + escapeJsString(appVersion)
                + "';window.__kulmsPlatform='android';");
        evaluateJs(webView, cssInjectionJs);

        String ja = jaMessagesJson.isEmpty() ? "{}" : jaMessagesJson;
        String en = enMessagesJson.isEmpty() ? "{}" : enMessagesJson;
        String localeJs = "(function(){"
                + "var ja=" + ja + ";"
                + "var en=" + en + ";"
                + "window.__kulmsResourceData={};"
                + "window.__kulmsResourceData['_locales/ja/messages.json']=JSON.stringify(ja);"
                + "window.__kulmsResourceData['_locales/en/messages.json']=JSON.stringify(en);"
                + "var l=(navigator.language||'ja').toLowerCase().indexOf('ja')===0?'ja':'en';"
                + "window.__kulmsSetShimMessages(l==='ja'?ja:en);"
                + "})();";
        evaluateJs(webView, localeJs);

        for (String name : SCRIPT_NAMES) {
            evaluateJs(webView, SCRIPT_CACHE.get(name));
        }
        Log.d(TAG, "ContentScriptInjector: injected all scripts for " + url);
    }

    private static boolean isLmsUrl(String url) {
        Uri uri = Uri.parse(url);
        return "https".equalsIgnoreCase(uri.getScheme()) && LMS_HOST.equals(uri.getHost());
    }

    private static void evaluateJs(WebView webView, String js) {
        if (js != null && !js.isEmpty()) {
            webView.evaluateJavascript(js, null);
        }
    }

    private static String loadAppVersion(Context context) {
        try {
            PackageManager manager = context.getPackageManager();
            String version = manager.getPackageInfo(context.getPackageName(), 0).versionName;
            return version == null ? "1.0.0" : version;
        } catch (PackageManager.NameNotFoundException | RuntimeException error) {
            return "1.0.0";
        }
    }

    private static String loadAsset(Context context, String path) {
        try (InputStream input = context.getAssets().open(path);
             Reader reader = new InputStreamReader(input, StandardCharsets.UTF_8)) {
            StringBuilder result = new StringBuilder();
            char[] buffer = new char[8192];
            int read;
            while ((read = reader.read(buffer)) != -1) {
                result.append(buffer, 0, read);
            }
            return result.toString();
        } catch (IOException | RuntimeException error) {
            Log.w(TAG, "ContentScriptInjector: asset not found: " + path);
            return "";
        }
    }

    private static String escapeJsString(String value) {
        return value.replace("\\", "\\\\")
                .replace("'", "\\'")
                .replace("\r", "\\r")
                .replace("\n", "\\n")
                .replace("\u2028", "\\u2028")
                .replace("\u2029", "\\u2029");
    }
}
