package com.radian0523.kulms_plus_for_android;

import android.Manifest;
import android.app.AlarmManager;
import android.app.NotificationManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URL;
import java.nio.charset.Charset;
import java.util.HashSet;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * JVM boundary used by the Rust core. All public signatures are part of the JNI contract.
 *
 * <pre>
 * String prefsGetString(Context,String,String)
 * String prefsGetString(Context,String,String,String)
 * void prefsSetString(Context,String,String,String)
 * void prefsRemove(Context,String,String)
 * String prefsGetStringSet(Context,String,String)
 * String prefsGetStringSet(Context,String,String,String)
 * void prefsSetStringSet(Context,String,String,String)
 * boolean prefsGetBoolean(Context,String,String,boolean)
 * void prefsSetBoolean(Context,String,String,boolean)
 * String secureEncrypt(Context,String)
 * String secureDecrypt(Context,String,String)
 * String nativeFetch(Context,String)
 * String readAsset(Context,String)
 * String getVersion(Context)
 * long nowMillis(Context)
 * void toast(Context,String)
 * </pre>
 */
public final class Platform {
    private static final String TAG = "Platform";
    private static final Charset UTF_8 = Charset.forName("UTF-8");
    private static final Charset EUC_JP = Charset.forName("EUC-JP");
    private static final Charset SHIFT_JIS = Charset.forName("Shift_JIS");
    private static final Pattern HEADER_CHARSET = Pattern.compile(
            "(?i)(?:^|;)\\s*charset\\s*=\\s*(?:\"([^\"]*)\"|([^;\\s]*))"
    );
    private static final Pattern META_CHARSET = Pattern.compile(
            "(?is)<meta\\b[^>]{0,2048}?charset\\s*=\\s*[\"']?\\s*([a-z0-9._-]+)"
    );
    private static final Handler MAIN_HANDLER = new Handler(Looper.getMainLooper());

    private Platform() {
    }

    public static String prefsGetString(Context context, String prefsName, String key) {
        return prefsGetString(context, prefsName, key, null);
    }

    public static String prefsGetString(Context context, String prefsName, String key, String defaultValue) {
        return preferences(context, prefsName).getString(key, defaultValue);
    }

    public static void prefsSetString(Context context, String prefsName, String key, String value) {
        preferences(context, prefsName).edit().putString(key, value).apply();
    }

    public static void prefsRemove(Context context, String prefsName, String key) {
        preferences(context, prefsName).edit().remove(key).apply();
    }

    public static String prefsGetStringSet(Context context, String prefsName, String key) {
        return prefsGetStringSet(context, prefsName, key, "[]");
    }

    /** Returns the stored set as a JSONArray string, or defaultValue when the key is absent. */
    public static String prefsGetStringSet(
            Context context,
            String prefsName,
            String key,
            String defaultValue
    ) {
        Set<String> values = preferences(context, prefsName).getStringSet(key, null);
        if (values == null) {
            return defaultValue;
        }
        return new JSONArray(values).toString();
    }

    /** Reads values from a JSONArray string and stores them as a SharedPreferences string set. */
    public static void prefsSetStringSet(
            Context context,
            String prefsName,
            String key,
            String valuesJson
    ) {
        try {
            JSONArray array = new JSONArray(valuesJson);
            Set<String> values = new HashSet<>();
            for (int i = 0; i < array.length(); i++) {
                values.add(array.getString(i));
            }
            preferences(context, prefsName).edit().putStringSet(key, values).apply();
        } catch (JSONException error) {
            throw new IllegalArgumentException("Invalid string-set JSON", error);
        }
    }

    public static boolean prefsGetBoolean(
            Context context,
            String prefsName,
            String key,
            boolean defaultValue
    ) {
        return preferences(context, prefsName).getBoolean(key, defaultValue);
    }

    public static void prefsSetBoolean(Context context, String prefsName, String key, boolean value) {
        preferences(context, prefsName).edit().putBoolean(key, value).apply();
    }

    /** Returns Base64 ciphertext and IV as JSON: {"data":"...","iv":"..."}. */
    public static String secureEncrypt(Context context, String plaintext) {
        return SecureStore.encrypt(context, plaintext);
    }

    /** Returns the decrypted UTF-8 plaintext. */
    public static String secureDecrypt(Context context, String data, String iv) {
        return SecureStore.decrypt(context, data, iv);
    }

    /** Performs an HTTPS GET and returns {"text":"...","status":200} or {"error":"..."}. */
    public static String nativeFetch(Context context, String rawUrl) {
        HttpURLConnection connection = null;
        try {
            URI uri = new URI(rawUrl);
            requireHttps(uri);
            String currentUrl = uri.toString();

            for (int redirects = 0; redirects <= 5; redirects++) {
                connection = (HttpURLConnection) new URL(currentUrl).openConnection();
                connection.setRequestMethod("GET");
                connection.setConnectTimeout(15000);
                connection.setReadTimeout(15000);
                connection.setInstanceFollowRedirects(false);

                // Use the encrypted cookie cache so the :sync process never
                // needs to initialize WebView or Chromium.
                String cookie = SessionCookies.getFor(context, currentUrl);
                if (cookie != null && !cookie.isEmpty()) {
                    connection.setRequestProperty("Cookie", cookie);
                }

                int status = connection.getResponseCode();
                if (isRedirect(status)) {
                    String location = connection.getHeaderField("Location");
                    connection.disconnect();
                    connection = null;
                    if (location == null || location.isEmpty()) {
                        return errorJson("Redirect location is missing");
                    }
                    if (redirects == 5) {
                        return errorJson("Too many redirects");
                    }
                    URI next = new URI(currentUrl).resolve(location);
                    requireHttps(next);
                    currentUrl = next.toString();
                    continue;
                }

                byte[] bytes;
                InputStream stream = status >= 400 ? connection.getErrorStream() : connection.getInputStream();
                if (stream == null) {
                    bytes = new byte[0];
                } else {
                    try (InputStream input = stream) {
                        bytes = readAll(input);
                    }
                }

                Charset charset = detectCharset(connection.getContentType(), bytes);
                String text = new String(bytes, charset);
                if (charset.equals(UTF_8) && bytes.length >= 3
                        && (bytes[0] & 0xff) == 0xef
                        && (bytes[1] & 0xff) == 0xbb
                        && (bytes[2] & 0xff) == 0xbf) {
                    text = text.substring(1);
                }
                return new JSONObject().put("text", text).put("status", status).toString();
            }
            return errorJson("Too many redirects");
        } catch (Exception error) {
            String message = error.getMessage();
            return errorJson(message == null || message.isEmpty() ? "Fetch failed" : message);
        } finally {
            if (connection != null) {
                connection.disconnect();
            }
        }
    }

    public static String readAsset(Context context, String path) {
        try (InputStream input = context.getAssets().open(path);
             Reader reader = new InputStreamReader(input, UTF_8)) {
            StringBuilder result = new StringBuilder();
            char[] buffer = new char[8192];
            int count;
            while ((count = reader.read(buffer)) != -1) {
                result.append(buffer, 0, count);
            }
            return result.toString();
        } catch (IOException error) {
            Log.w(TAG, "Asset not found or unreadable: " + path, error);
            return "";
        }
    }

    public static String getVersion(Context context) {
        try {
            String version = context.getPackageManager()
                    .getPackageInfo(context.getPackageName(), 0).versionName;
            return version == null || version.isEmpty() ? "1.0.0" : version;
        } catch (Exception error) {
            Log.w(TAG, "Unable to read app version", error);
            return "1.0.0";
        }
    }

    public static long nowMillis(Context context) {
        return System.currentTimeMillis();
    }

    public static boolean notificationPermissionGranted(Context context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            return false;
        }
        NotificationManager manager = (NotificationManager)
                context.getSystemService(Context.NOTIFICATION_SERVICE);
        return manager != null && manager.areNotificationsEnabled();
    }

    public static boolean exactAlarmAllowed(Context context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            return true;
        }
        AlarmManager manager = (AlarmManager) context.getSystemService(Context.ALARM_SERVICE);
        return manager != null && manager.canScheduleExactAlarms();
    }

    public static boolean ignoringBatteryOptimizations(Context context) {
        PowerManager manager = (PowerManager)
                context.getSystemService(Context.POWER_SERVICE);
        return manager != null
                && manager.isIgnoringBatteryOptimizations(context.getPackageName());
    }

    public static boolean isDarkMode(Context context) {
        return (context.getResources().getConfiguration().uiMode
                & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
    }

    public static void toast(final Context context, final String message) {
        MAIN_HANDLER.post(new Runnable() {
            @Override
            public void run() {
                Toast.makeText(context.getApplicationContext(), message, Toast.LENGTH_SHORT).show();
            }
        });
    }

    private static SharedPreferences preferences(Context context, String prefsName) {
        return context.getApplicationContext().getSharedPreferences(prefsName, Context.MODE_PRIVATE);
    }

    private static void requireHttps(URI uri) {
        if (!"https".equalsIgnoreCase(uri.getScheme()) || uri.getHost() == null) {
            throw new IllegalArgumentException("HTTPS URL required");
        }
    }

    private static boolean isRedirect(int status) {
        return status == 300 || status == 301 || status == 302
                || status == 303 || status == 307 || status == 308;
    }

    private static Charset detectCharset(String contentType, byte[] bytes) {
        String header = contentType == null ? "" : contentType;
        Matcher matcher = HEADER_CHARSET.matcher(header);
        if (matcher.find()) {
            String label = matcher.group(1) != null ? matcher.group(1) : matcher.group(2);
            Charset charset = charsetForLabel(label);
            if (charset != null) {
                return charset;
            }
        }

        int length = Math.min(bytes.length, 8192);
        String prefix = new String(bytes, 0, length, Charset.forName("US-ASCII"));
        matcher = META_CHARSET.matcher(prefix);
        if (matcher.find()) {
            Charset charset = charsetForLabel(matcher.group(1));
            if (charset != null) {
                return charset;
            }
        }
        return UTF_8;
    }

    private static Charset charsetForLabel(String label) {
        if (label == null) {
            return null;
        }
        String normalized = label.trim().toLowerCase().replace("_", "-");
        if (normalized.isEmpty()) {
            return null;
        }
        if (normalized.equals("utf-8") || normalized.equals("utf8")) {
            return UTF_8;
        }
        if (normalized.equals("euc-jp") || normalized.equals("eucjp")
                || normalized.equals("x-euc-jp")) {
            return EUC_JP;
        }
        if (normalized.equals("shift-jis") || normalized.equals("shiftjis")
                || normalized.equals("sjis") || normalized.equals("x-sjis")
                || normalized.equals("ms-kanji") || normalized.equals("windows-31j")
                || normalized.equals("cp932")) {
            return SHIFT_JIS;
        }
        try {
            return Charset.forName(label);
        } catch (Exception error) {
            return null;
        }
    }

    private static byte[] readAll(InputStream input) throws IOException {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        int count;
        while ((count = input.read(buffer)) != -1) {
            output.write(buffer, 0, count);
        }
        return output.toByteArray();
    }

    private static String errorJson(String message) {
        try {
            return new JSONObject().put("error", message).toString();
        } catch (JSONException error) {
            return "{\"error\":\"Fetch failed\"}";
        }
    }
}
