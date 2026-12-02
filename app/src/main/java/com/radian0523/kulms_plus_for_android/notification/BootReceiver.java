package com.radian0523.kulms_plus_for_android.notification;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

import com.radian0523.kulms_plus_for_android.RustBridge;
import com.radian0523.kulms_plus_for_android.background.BackgroundScheduler;

/** Rebuilds the notification plan in Rust after a device reboot. */
public class BootReceiver extends BroadcastReceiver {
    private static final String TAG = "BootReceiver";

    @Override
    public void onReceive(Context context, Intent intent) {
        if (intent == null) {
            return;
        }
        String action = intent.getAction();
        if (!Intent.ACTION_BOOT_COMPLETED.equals(action)
                && !Intent.ACTION_MY_PACKAGE_REPLACED.equals(action)) {
            return;
        }
        BackgroundScheduler.schedule(context);
        try {
            String command = RustBridge.onBoot();
            if (command != null && !command.isEmpty()) {
                NotificationAdapter.apply(context, command);
            }
        } catch (Exception | UnsatisfiedLinkError error) {
            Log.e(TAG, "Unable to restore notifications after boot", error);
        }
    }
}
