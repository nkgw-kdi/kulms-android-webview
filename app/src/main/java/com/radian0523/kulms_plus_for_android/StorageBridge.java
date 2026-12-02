package com.radian0523.kulms_plus_for_android;

import android.webkit.JavascriptInterface;

/**
 * JavaScript interface exposed as {@code Android} by the LMS WebView.
 *
 * <p>This is deliberately a thin transport for the existing
 * {@code Android.kulmsStorageRequest(json)} protocol. Rust validates the
 * request and returns a safe callback command.</p>
 */
public final class StorageBridge {
    public interface Listener {
        void onStorageRequest(String json);
    }

    private final Listener listener;

    public StorageBridge(Listener listener) {
        if (listener == null) {
            throw new IllegalArgumentException("listener == null");
        }
        this.listener = listener;
    }

    /** Called on a WebView JavaScript bridge thread. */
    @JavascriptInterface
    public void kulmsStorageRequest(String json) {
        if (json != null) {
            listener.onStorageRequest(json);
        }
    }
}
