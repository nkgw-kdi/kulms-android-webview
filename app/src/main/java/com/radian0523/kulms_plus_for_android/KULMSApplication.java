package com.radian0523.kulms_plus_for_android;

import android.app.Application;
import android.os.Build;

import com.radian0523.kulms_plus_for_android.background.BackgroundScheduler;
import com.radian0523.kulms_plus_for_android.notification.NotificationAdapter;

import java.io.FileInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/** Initializes the Rust core and process-wide Android helpers. */
public final class KULMSApplication extends Application {
    @Override
    public void onCreate() {
        super.onCreate();

        if (isMainProcess()) {
            RustBridge.initialize(this);
            ContentScriptInjector.init(this);
            NotificationAdapter.createChannel(this);
            BackgroundScheduler.schedule(this);
        }
        // The short-lived :sync process stays as light as possible. Its
        // JobService initializes Rust only when a session cookie exists.
    }

    private boolean isMainProcess() {
        String processName = null;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            processName = getProcessName();
        }
        if (processName == null) {
            processName = readProcessName();
        }
        return processName == null || getPackageName().equals(processName);
    }

    private static String readProcessName() {
        try (FileInputStream input = new FileInputStream("/proc/self/cmdline")) {
            byte[] bytes = new byte[256];
            int count = input.read(bytes);
            if (count <= 0) {
                return null;
            }
            int end = 0;
            while (end < count && bytes[end] != 0) {
                end++;
            }
            return new String(bytes, 0, end, StandardCharsets.UTF_8);
        } catch (IOException error) {
            return null;
        }
    }
}
