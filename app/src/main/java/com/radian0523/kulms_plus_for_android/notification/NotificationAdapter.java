package com.radian0523.kulms_plus_for_android.notification;

import android.Manifest;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ShortcutManager;
import android.content.pm.ShortcutInfo;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.util.Log;

import com.radian0523.kulms_plus_for_android.MainActivity;
import com.radian0523.kulms_plus_for_android.R;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** Applies Rust notification commands using Android framework APIs only. */
public final class NotificationAdapter {
    private static final String TAG = "NotificationAdapter";
    private static final String CHANNEL_ID = "kulms_deadline";
    private static final String PREFS_NAME = "kulms_background";
    private static final String LAST_LOGIN_NOTICE_KEY = "lastLoginNoticeAt";

    private NotificationAdapter() {
    }

    public static void createChannel(Context context) {
        NotificationManager manager = (NotificationManager)
                context.getSystemService(Context.NOTIFICATION_SERVICE);
        if (manager == null) {
            return;
        }
        NotificationChannel channel = new NotificationChannel(
                CHANNEL_ID,
                context.getString(R.string.notif_channel_name),
                NotificationManager.IMPORTANCE_HIGH
        );
        channel.setDescription(context.getString(R.string.notif_channel_desc));
        manager.createNotificationChannel(channel);
    }

    public static void apply(Context context, String commandJson) {
        try {
            apply(context, new JSONObject(commandJson));
        } catch (JSONException error) {
            throw new IllegalArgumentException("Invalid notification command", error);
        }
    }

    public static void apply(Context context, JSONObject command) {
        createChannel(context);

        JSONArray cancelIds = command.optJSONArray("cancelAlarmIds");
        if (cancelIds != null) {
            for (int i = 0; i < cancelIds.length(); i++) {
                cancelAlarm(context, cancelIds.optInt(i, 0));
            }
        }

        JSONArray alarms = command.optJSONArray("alarms");
        if (alarms != null) {
            for (int i = 0; i < alarms.length(); i++) {
                JSONObject alarm = alarms.optJSONObject(i);
                if (alarm != null) {
                    scheduleAlarm(
                            context,
                            alarm.optInt("id", 0),
                            alarm.optString("title", ""),
                            alarm.optString("body", ""),
                            alarm.optLong("triggerAt", 0L),
                            alarm.optString("url", ""),
                            alarm.optLong("deadline", 0L),
                            alarm.optString("assignmentName", ""),
                            alarm.optString("courseName", "")
                    );
                }
            }
        }

        JSONArray notifications = command.optJSONArray("notifications");
        if (notifications != null) {
            for (int i = 0; i < notifications.length(); i++) {
                JSONObject notification = notifications.optJSONObject(i);
                if (notification != null) {
                    showNotification(
                            context,
                            notification.optInt("id", 0),
                            notification.optString("title", ""),
                            notification.optString("body", ""),
                            notification.optString("url", "")
                    );
                }
            }
        }

        JSONArray shortcuts = command.optJSONArray("shortcuts");
        if (shortcuts != null) {
            applyShortcuts(context, shortcuts);
        }
    }

    /** Shows at most one session-expiry notice per 24 hours. */
    public static void showSessionExpired(Context context) {
        long now = System.currentTimeMillis();
        long last = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .getLong(LAST_LOGIN_NOTICE_KEY, 0L);
        if (now - last < 24L * 60L * 60L * 1000L) {
            return;
        }
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .edit()
                .putLong(LAST_LOGIN_NOTICE_KEY, now)
                .apply();
        showNotification(
                context,
                9901,
                "KULMS+ の再ログインが必要です",
                "LMS のセッションが切れました。アプリを開いてログインしてください。",
                ""
        );
    }

    public static void showNotification(
            Context context,
            int id,
            String title,
            String body,
            String url
    ) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            return;
        }

        Intent tapIntent = new Intent(context, MainActivity.class);
        tapIntent.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        if (url != null && !url.isEmpty()) {
            tapIntent.putExtra("targetUrl", url);
        }
        PendingIntent tapPendingIntent = PendingIntent.getActivity(
                context,
                id,
                tapIntent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );

        Notification.Builder builder = new Notification.Builder(context, CHANNEL_ID)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle(title)
                .setContentText(body)
                .setPriority(Notification.PRIORITY_HIGH)
                .setAutoCancel(true)
                .setContentIntent(tapPendingIntent);
        if (body != null && !body.isEmpty()) {
            builder.setStyle(new Notification.BigTextStyle().bigText(body));
        }

        NotificationManager manager = (NotificationManager)
                context.getSystemService(Context.NOTIFICATION_SERVICE);
        if (manager != null) {
            manager.notify(id, builder.build());
        }
    }

    private static void scheduleAlarm(
            Context context,
            int id,
            String title,
            String body,
            long triggerAt,
            String url,
            long deadline,
            String assignmentName,
            String courseName
    ) {
        AlarmManager manager = (AlarmManager) context.getSystemService(Context.ALARM_SERVICE);
        if (manager == null) {
            return;
        }

        Intent intent = new Intent(context, NotificationReceiver.class);
        intent.putExtra("id", id);
        intent.putExtra("title", title);
        intent.putExtra("body", body);
        intent.putExtra("url", url);
        intent.putExtra("deadline", deadline);
        intent.putExtra("assignmentName", assignmentName);
        intent.putExtra("courseName", courseName);
        PendingIntent pendingIntent = PendingIntent.getBroadcast(
                context,
                id,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );

        boolean canScheduleExact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S
                || manager.canScheduleExactAlarms();
        if (canScheduleExact) {
            try {
                manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAt, pendingIntent);
                return;
            } catch (SecurityException error) {
                Log.w(TAG, "Exact alarm permission was revoked; using inexact alarm", error);
            }
        }
        manager.set(AlarmManager.RTC_WAKEUP, triggerAt, pendingIntent);
    }

    private static void cancelAlarm(Context context, int id) {
        AlarmManager manager = (AlarmManager) context.getSystemService(Context.ALARM_SERVICE);
        if (manager == null) {
            return;
        }
        Intent intent = new Intent(context, NotificationReceiver.class);
        PendingIntent pendingIntent = PendingIntent.getBroadcast(
                context,
                id,
                intent,
                PendingIntent.FLAG_NO_CREATE | PendingIntent.FLAG_IMMUTABLE
        );
        if (pendingIntent != null) {
            manager.cancel(pendingIntent);
            pendingIntent.cancel();
        }
    }

    private static void applyShortcuts(Context context, JSONArray values) {
        ShortcutManager manager = (ShortcutManager) context.getSystemService(Context.SHORTCUT_SERVICE);
        if (manager == null) {
            return;
        }

        List<ShortcutInfo> shortcuts = new ArrayList<>();
        int maxCount = manager.getMaxShortcutCountPerActivity();
        for (int i = 0; i < values.length() && shortcuts.size() < maxCount; i++) {
            JSONObject value = values.optJSONObject(i);
            if (value == null) {
                continue;
            }
            String id = value.optString("id", "");
            String label = value.optString("label", "");
            String longLabel = value.optString("longLabel", "");
            String url = value.optString("url", "");
            if (id.isEmpty() || label.isEmpty()) {
                continue;
            }

            Intent intent = new Intent(context, MainActivity.class);
            intent.setAction(Intent.ACTION_VIEW);
            if (!url.isEmpty()) {
                intent.putExtra("targetUrl", url);
            }

            ShortcutInfo.Builder builder = new ShortcutInfo.Builder(context, id)
                    .setShortLabel(label)
                    .setIcon(Icon.createWithResource(context, R.mipmap.ic_launcher))
                    .setIntent(intent);
            if (!longLabel.isEmpty()) {
                builder.setLongLabel(longLabel);
            }
            shortcuts.add(builder.build());
        }

        try {
            if (shortcuts.isEmpty()) {
                manager.removeAllDynamicShortcuts();
            } else {
                manager.setDynamicShortcuts(shortcuts);
            }
        } catch (RuntimeException error) {
            Log.w(TAG, "Unable to update dynamic shortcuts", error);
        }
    }
}
