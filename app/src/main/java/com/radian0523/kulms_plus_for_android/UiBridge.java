package com.radian0523.kulms_plus_for_android;

import android.webkit.JavascriptInterface;

/**
 * JavaScript interface exposed as {@code AndroidUi} by the UI WebView.
 */
public final class UiBridge {
    public interface Listener {
        void onUiAction(String json);
    }

    private final Listener listener;

    public UiBridge(Listener listener) {
        if (listener == null) {
            throw new IllegalArgumentException("listener == null");
        }
        this.listener = listener;
    }

    /**
     * Called on a WebView JavaScript bridge thread. The listener must marshal
     * the request to the main thread before changing Rust or Android UI state.
     */
    @JavascriptInterface
    public void uiAction(String json) {
        if (json != null) {
            listener.onUiAction(json);
        }
    }
}
