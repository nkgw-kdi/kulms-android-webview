package com.radian0523.kulms_plus_for_android;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.graphics.Color;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.webkit.CookieManager;
import android.webkit.DownloadListener;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.ImageButton;
import android.widget.LinearLayout;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.Charset;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** WebView file preview adapter ported from FileViewerActivity.kt. */
public class FileViewerActivity extends Activity {
    public static final String EXTRA_URL = "url";
    private static final String TAG = "FileViewer";
    private static final String LOADING_HTML =
            "<html><body style=\"display:flex;justify-content:center;align-items:center;"
                    + "height:100vh;margin:0;font-family:sans-serif;background:#fafafa;"
                    + "color:#555;font-size:16px;\"><p>読み込み中...</p></body></html>";

    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final ExecutorService downloadExecutor = Executors.newSingleThreadExecutor();
    private WebView webView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        String url = getIntent() == null ? null : getIntent().getStringExtra(EXTRA_URL);
        if (url == null || url.isEmpty()) {
            finish();
            return;
        }

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.WHITE);

        LinearLayout toolbar = new LinearLayout(this);
        toolbar.setOrientation(LinearLayout.HORIZONTAL);
        toolbar.setGravity(Gravity.CENTER_VERTICAL | Gravity.END);
        toolbar.setBackgroundColor(Color.rgb(33, 33, 33));
        int toolbarHeight = dp(56);
        toolbar.setLayoutParams(new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, toolbarHeight
        ));

        ImageButton saveButton = new ImageButton(this);
        saveButton.setImageResource(android.R.drawable.ic_menu_save);
        saveButton.setContentDescription("保存");
        saveButton.setBackgroundColor(Color.TRANSPARENT);
        saveButton.setColorFilter(Color.WHITE);
        saveButton.setPadding(dp(16), dp(12), dp(16), dp(12));
        saveButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                saveCurrentFile();
            }
        });
        toolbar.addView(saveButton, new LinearLayout.LayoutParams(toolbarHeight, toolbarHeight));

        ImageButton closeButton = new ImageButton(this);
        closeButton.setImageResource(android.R.drawable.ic_menu_close_clear_cancel);
        closeButton.setContentDescription(getString(R.string.close));
        closeButton.setBackgroundColor(Color.TRANSPARENT);
        closeButton.setColorFilter(Color.WHITE);
        closeButton.setPadding(dp(16), dp(12), dp(16), dp(12));
        closeButton.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                finish();
            }
        });
        toolbar.addView(closeButton, new LinearLayout.LayoutParams(toolbarHeight, toolbarHeight));
        root.addView(toolbar);

        webView = new WebView(this);
        root.addView(webView, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f
        ));
        setContentView(root);
        configureWebView(url);
    }

    @SuppressLint("SetJavaScriptEnabled")
    private void configureWebView(String url) {
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setSupportZoom(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        settings.setLoadWithOverviewMode(true);
        settings.setUseWideViewPort(true);

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(
                    WebView view,
                    WebResourceRequest request
            ) {
                if (!request.isForMainFrame() || !"GET".equals(request.getMethod())) {
                    return null;
                }
                String requestUrl = request.getUrl().toString();
                if (!requestUrl.startsWith("https://") && !requestUrl.startsWith("http://")) {
                    return null;
                }
                String cookie = CookieManager.getInstance().getCookie(requestUrl);
                String mime = probeContentType(requestUrl, cookie);
                String normalized = mime.split(";", 2)[0].trim().toLowerCase(Locale.ROOT);
                if (normalized.isEmpty() || normalized.equals("text/html")
                        || normalized.equals("application/xhtml+xml")) {
                    return null;
                }

                final String requestCookie = cookie == null ? "" : cookie;
                downloadExecutor.execute(new Runnable() {
                    @Override
                    public void run() {
                        File file = FileHelper.downloadFile(
                                getCacheDir(), requestUrl, requestCookie
                        );
                        if (file != null) {
                            mainHandler.post(new Runnable() {
                                @Override
                                public void run() {
                                    FileHelper.openChooser(FileViewerActivity.this, file);
                                    finish();
                                }
                            });
                        }
                    }
                });
                return new WebResourceResponse(
                        "text/html", "UTF-8",
                        new ByteArrayInputStream(LOADING_HTML.getBytes(Charset.forName("UTF-8")))
                );
            }
        });

        webView.setDownloadListener(new DownloadListener() {
            @Override
            public void onDownloadStart(
                    String downloadUrl,
                    String userAgent,
                    String contentDisposition,
                    String mimeType,
                    long contentLength
            ) {
                String cookie = CookieManager.getInstance().getCookie(downloadUrl);
                final String requestUrl = downloadUrl;
                final String requestCookie = cookie == null ? "" : cookie;
                final String disposition = contentDisposition == null ? "" : contentDisposition;
                final String type = mimeType == null ? "" : mimeType;
                downloadExecutor.execute(new Runnable() {
                    @Override
                    public void run() {
                        File file = FileHelper.downloadFile(
                                getCacheDir(), requestUrl, requestCookie, disposition, type
                        );
                        if (file != null) {
                            mainHandler.post(new Runnable() {
                                @Override
                                public void run() {
                                    FileHelper.openChooser(FileViewerActivity.this, file, type);
                                }
                            });
                        }
                    }
                });
            }
        });

        CookieManager.getInstance().setAcceptCookie(true);
        CookieManager.getInstance().setAcceptThirdPartyCookies(webView, true);
        webView.loadUrl(url);
    }

    private void saveCurrentFile() {
        if (webView == null || webView.getUrl() == null) {
            return;
        }
        final String currentUrl = webView.getUrl();
        String cookie = CookieManager.getInstance().getCookie(currentUrl);
        final String requestCookie = cookie == null ? "" : cookie;
        downloadExecutor.execute(new Runnable() {
            @Override
            public void run() {
                File file = FileHelper.downloadFile(getCacheDir(), currentUrl, requestCookie);
                if (file != null) {
                    mainHandler.post(new Runnable() {
                        @Override
                        public void run() {
                            FileHelper.openChooser(FileViewerActivity.this, file);
                        }
                    });
                }
            }
        });
    }

    private String probeContentType(String requestUrl, String cookie) {
        HttpURLConnection connection = null;
        try {
            connection = (HttpURLConnection) new URL(requestUrl).openConnection();
            connection.setRequestMethod("HEAD");
            if (cookie != null && !cookie.isEmpty()) {
                connection.setRequestProperty("Cookie", cookie);
            }
            connection.setRequestProperty("User-Agent", "Mozilla/5.0 (Android)");
            connection.setConnectTimeout(10000);
            connection.setReadTimeout(10000);
            connection.setInstanceFollowRedirects(true);
            String type = connection.getContentType();
            return type == null ? "" : type;
        } catch (Exception error) {
            Log.w(TAG, "HEAD request failed", error);
            return "";
        } finally {
            if (connection != null) {
                connection.disconnect();
            }
        }
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onDestroy() {
        mainHandler.removeCallbacksAndMessages(null);
        downloadExecutor.shutdownNow();
        if (webView != null) {
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }
}
