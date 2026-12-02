package com.radian0523.kulms_plus_for_android;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.webkit.CookieManager;
import android.webkit.MimeTypeMap;
import android.net.Uri;

import androidx.core.content.FileProvider;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLDecoder;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** File download and naming helpers shared by the Android adapters. */
public final class FileHelper {
    private static final String TAG = "FileHelper";
    private static final ExecutorService DOWNLOAD_EXECUTOR = Executors.newSingleThreadExecutor();
    private static final Pattern EXTENDED_FILENAME = Pattern.compile(
            "(?i)\\bfilename\\*\\s*=\\s*(?:\"([^\"]*)\"|([^;]+))"
    );
    private static final Pattern QUOTED_OR_TOKEN_FILENAME = Pattern.compile(
            "(?i)\\bfilename\\s*=\\s*(?:\"((?:\\\\.|[^\"\\\\])*)\"|([^;]+))"
    );

    private FileHelper() {
    }

    public static void openFile(Context context, String url) {
        if (url == null || url.isEmpty()) {
            return;
        }
        Intent intent = new Intent(context, FileViewerActivity.class);
        intent.putExtra(FileViewerActivity.EXTRA_URL, url);
        if (!(context instanceof Activity)) {
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        }
        try {
            context.startActivity(intent);
        } catch (ActivityNotFoundException error) {
            Log.w(TAG, "File viewer is unavailable", error);
            Platform.toast(context, "ファイルビューアを起動できません");
        }
    }

    public static void downloadAndOpen(
            final Context context,
            final String url,
            final String userAgent,
            final String contentDisposition,
            final String mimeType
    ) {
        if (url == null || url.isEmpty()) {
            return;
        }
        final Context appContext = context.getApplicationContext();
        DOWNLOAD_EXECUTOR.execute(new Runnable() {
            @Override
            public void run() {
                String cookie = CookieManager.getInstance().getCookie(url);
                File file = downloadFile(
                        appContext.getCacheDir(), url, cookie, contentDisposition, mimeType
                );
                if (file == null) {
                    return;
                }
                Runnable open = new Runnable() {
                    @Override
                    public void run() {
                        if (context instanceof Activity) {
                            Activity activity = (Activity) context;
                            if (activity.isFinishing() || activity.isDestroyed()) {
                                return;
                            }
                            openChooser(activity, file, mimeType);
                        } else {
                            openChooser(appContext, file, mimeType);
                        }
                    }
                };
                if (context instanceof Activity) {
                    ((Activity) context).runOnUiThread(open);
                } else {
                    new Handler(Looper.getMainLooper()).post(open);
                }
            }
        });
    }

    public static File downloadFile(Context context, String url, String cookie) {
        return downloadFile(context.getCacheDir(), url, cookie, "", "");
    }

    public static File downloadFile(Context context, String url, String cookie,
                                    String contentDisposition, String mimeType) {
        return downloadFile(context.getCacheDir(), url, cookie, contentDisposition, mimeType);
    }

    public static File downloadFile(File cacheDir, String url, String cookie) {
        return downloadFile(cacheDir, url, cookie, "", "");
    }

    public static File downloadFile(
            File cacheDir,
            String url,
            String cookie,
            String contentDisposition,
            String mimeType
    ) {
        HttpURLConnection connection = null;
        File temporary = null;
        try {
            connection = (HttpURLConnection) new URL(url).openConnection();
            connection.setRequestMethod("GET");
            if (cookie != null && !cookie.isEmpty()) {
                connection.setRequestProperty("Cookie", cookie);
            }
            connection.setRequestProperty("User-Agent", "Mozilla/5.0 (Android)");
            connection.setConnectTimeout(30000);
            connection.setReadTimeout(60000);
            connection.setInstanceFollowRedirects(true);

            int status = connection.getResponseCode();
            if (status < 200 || status >= 300) {
                return null;
            }

            String disposition = contentDisposition == null ? "" : contentDisposition;
            if (disposition.isEmpty()) {
                String header = connection.getHeaderField("Content-Disposition");
                disposition = header == null ? "" : header;
            }
            String type = mimeType == null ? "" : mimeType;
            if (type.isEmpty()) {
                String header = connection.getContentType();
                type = header == null ? "" : header;
            }

            String filename = extractFilename(disposition, url, type);
            File directory = cacheDir.getCanonicalFile();
            if (!directory.exists() && !directory.mkdirs()) {
                throw new IOException("Unable to create cache directory");
            }
            File destination = new File(directory, filename).getCanonicalFile();
            if (!directory.equals(destination.getParentFile())) {
                throw new IOException("Download filename escaped the cache directory");
            }

            temporary = File.createTempFile("kulms-download-", ".part", directory);
            try (InputStream input = connection.getInputStream();
                 OutputStream output = new FileOutputStream(temporary)) {
                byte[] buffer = new byte[8192];
                int count;
                while ((count = input.read(buffer)) != -1) {
                    output.write(buffer, 0, count);
                }
            }

            if (destination.exists() && !destination.delete()) {
                throw new IOException("Unable to replace existing download");
            }
            if (!temporary.renameTo(destination)) {
                throw new IOException("Unable to finish download");
            }
            return destination;
        } catch (Exception error) {
            Log.e(TAG, "Download failed", error);
            return null;
        } finally {
            if (connection != null) {
                connection.disconnect();
            }
            if (temporary != null && temporary.exists()) {
                temporary.delete();
            }
        }
    }

    public static String extractFilename(String contentDisposition, String url, String mimeType) {
        String header = contentDisposition == null ? "" : contentDisposition;
        Matcher extended = EXTENDED_FILENAME.matcher(header);
        if (extended.find()) {
            String value = (extended.group(1) != null ? extended.group(1) : extended.group(2)).trim();
            String[] parts = value.split("'", 3);
            String encoded = parts.length == 3 ? parts[2] : value;
            String charset = parts.length == 3 ? parts[0] : "UTF-8";
            String decoded = decodeUrlComponent(encoded, charset);
            String basename = safeBasename(decoded);
            if (!basename.isEmpty()) {
                return basename;
            }
        }

        Matcher regular = QUOTED_OR_TOKEN_FILENAME.matcher(header);
        if (regular.find()) {
            String value = regular.group(1) != null ? regular.group(1) : regular.group(2);
            value = value.replaceAll("\\\\(.)", "$1").trim();
            String basename = safeBasename(value);
            if (!basename.isEmpty()) {
                return basename;
            }
        }

        String path = url == null ? "" : url;
        try {
            path = new URL(url).getPath();
        } catch (Exception ignored) {
            // A malformed URL is still reduced to a basename below.
        }
        int slash = path.lastIndexOf('/');
        String candidate = slash >= 0 ? path.substring(slash + 1) : path;
        String basename = safeBasename(decodeUrlComponent(candidate, "UTF-8"));
        if (!basename.isEmpty()) {
            return basename;
        }

        String baseMime = mimeType == null ? "" : mimeType.split(";", 2)[0].trim();
        String extension = MimeTypeMap.getSingleton()
                .getExtensionFromMimeType(baseMime.toLowerCase(Locale.ROOT));
        if (extension == null || extension.isEmpty()) {
            extension = "bin";
        }
        extension = extension.replaceAll("[^a-zA-Z0-9]", "");
        if (extension.isEmpty()) {
            extension = "bin";
        }
        return "download_" + System.currentTimeMillis() + "." + extension;
    }

    /** Reduces untrusted names to one non-special path component. */
    public static String safeBasename(String candidate) {
        if (candidate == null) {
            return "";
        }
        String value = candidate.replace('\\', '/');
        int slash = value.lastIndexOf('/');
        if (slash >= 0) {
            value = value.substring(slash + 1);
        }
        StringBuilder cleaned = new StringBuilder(value.length());
        for (int i = 0; i < value.length(); i++) {
            char character = value.charAt(i);
            if (!Character.isISOControl(character)) {
                cleaned.append(character);
            }
        }
        value = cleaned.toString().trim();
        return value.isEmpty() || value.equals(".") || value.equals("..") ? "" : value;
    }

    public static void openChooser(Context context, File file) {
        openChooser(context, file, null);
    }

    public static void openChooser(Context context, File file, String mimeType) {
        String mime = mimeType == null ? "" : mimeType.split(";", 2)[0].trim();
        if (mime.isEmpty()) {
            String extension = file.getName();
            int dot = extension.lastIndexOf('.');
            extension = dot >= 0 ? extension.substring(dot + 1).toLowerCase(Locale.ROOT) : "";
            mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension);
        }
        if (mime == null || mime.isEmpty()) {
            mime = "application/octet-stream";
        }

        Uri uri = FileProvider.getUriForFile(
                context, context.getPackageName() + ".fileprovider", file
        );
        Intent view = new Intent(Intent.ACTION_VIEW);
        view.setDataAndType(uri, mime);
        view.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        Intent chooser = Intent.createChooser(view, "ファイルを開く");
        if (!(context instanceof Activity)) {
            chooser.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        }
        try {
            context.startActivity(chooser);
        } catch (ActivityNotFoundException error) {
            Log.w(TAG, "No application can open the downloaded file", error);
            Platform.toast(context, "ファイルを開くアプリがありません");
        }
    }

    private static String decodeUrlComponent(String value, String charset) {
        if (value == null || value.isEmpty()) {
            return "";
        }
        try {
            return URLDecoder.decode(value, charset);
        } catch (Exception error) {
            try {
                return URLDecoder.decode(value, "UTF-8");
            } catch (Exception ignored) {
                return value;
            }
        }
    }
}
