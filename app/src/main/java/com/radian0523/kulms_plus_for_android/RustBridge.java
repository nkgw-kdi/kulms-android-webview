package com.radian0523.kulms_plus_for_android;

import android.content.Context;

/**
 * JNI entry points for the Rust application core.
 *
 * <p>All methods other than {@link #initialize(Context)} return a UTF-8 JSON
 * command object. The Android shell is responsible for executing that object;
 * unknown command fields must be ignored.</p>
 */
public final class RustBridge {
    static {
        System.loadLibrary("kulms_rust");
    }

    private RustBridge() {
    }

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
}
