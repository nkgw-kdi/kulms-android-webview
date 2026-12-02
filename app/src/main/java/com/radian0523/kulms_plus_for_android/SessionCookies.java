package com.radian0523.kulms_plus_for_android;

import android.content.Context;
import android.content.SharedPreferences;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * Encrypted cache of the LMS session cookie for short-lived background syncs.
 *
 * <p>The background process must not initialize WebView just to read a cookie.
 * MainActivity therefore records the LMS cookie after page loads, and Platform
 * uses this cache for HTTP requests. Cookies are only returned for the LMS
 * origin.</p>
 */
public final class SessionCookies {
    private static final String TAG = "SessionCookies";
    private static final String PREFS_NAME = "kulms_background";
    private static final String DATA_KEY = "lms_cookie_data";
    private static final String IV_KEY = "lms_cookie_iv";
    private static final String LMS_HOST = "lms.gakusei.kyoto-u.ac.jp";

    private SessionCookies() {
    }

    /** Encrypts and stores the LMS Cookie header. */
    public static void save(Context context, String cookie) {
        if (cookie == null || cookie.isEmpty()) {
            return;
        }
        try {
            JSONObject encrypted = new JSONObject(SecureStore.encrypt(context, cookie));
            preferences(context).edit()
                    .putString(DATA_KEY, encrypted.getString("data"))
                    .putString(IV_KEY, encrypted.getString("iv"))
                    .apply();
        } catch (RuntimeException | JSONException error) {
            Log.w(TAG, "Unable to cache the LMS session cookie", error);
        }
    }

    /** Returns the stored LMS Cookie header, or null. */
    public static String get(Context context) {
        SharedPreferences preferences = preferences(context);
        String data = preferences.getString(DATA_KEY, null);
        String iv = preferences.getString(IV_KEY, null);
        if (data == null || iv == null) {
            return null;
        }
        try {
            return SecureStore.decrypt(context, data, iv);
        } catch (RuntimeException error) {
            Log.w(TAG, "Unable to decrypt the LMS session cookie", error);
            return null;
        }
    }

    /** Returns the cookie only for the LMS origin, avoiding cross-host leakage. */
    public static String getFor(Context context, String url) {
        if (url == null || !url.toLowerCase().contains("://" + LMS_HOST + "/")) {
            return null;
        }
        return get(context);
    }

    public static void clear(Context context) {
        preferences(context).edit()
                .remove(DATA_KEY)
                .remove(IV_KEY)
                .apply();
    }

    private static SharedPreferences preferences(Context context) {
        return context.getApplicationContext()
                .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
    }
}
