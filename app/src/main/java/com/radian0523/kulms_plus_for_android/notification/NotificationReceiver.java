package com.radian0523.kulms_plus_for_android.notification;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

import com.radian0523.kulms_plus_for_android.RustBridge;

import org.json.JSONObject;

/** Forwards an alarm event to Rust and applies the returned framework command. */
public class NotificationReceiver extends BroadcastReceiver {
    private static final String TAG = "NotificationReceiver";

    @Override
    public void onReceive(Context context, Intent intent) {
        if (intent == null) {
            return;
        }
        String title = intent.getStringExtra("title");
        String body = intent.getStringExtra("body");
        if (title == null || body == null) {
            return;
        }

        try {
            JSONObject alarm = new JSONObject();
            alarm.put("id", intent.getIntExtra("id", 0));
            alarm.put("title", title);
            alarm.put("body", body);
            alarm.put("url", intent.getStringExtra("url") == null
                    ? "" : intent.getStringExtra("url"));
            alarm.put("deadline", intent.getLongExtra("deadline", 0L));
            alarm.put("assignmentName", intent.getStringExtra("assignmentName") == null
                    ? "" : intent.getStringExtra("assignmentName"));
            alarm.put("courseName", intent.getStringExtra("courseName") == null
                    ? "" : intent.getStringExtra("courseName"));

            String command = RustBridge.onAlarm(alarm.toString());
            if (command != null && !command.isEmpty()) {
                NotificationAdapter.apply(context, command);
            }
        } catch (Exception | UnsatisfiedLinkError error) {
            Log.e(TAG, "Unable to handle alarm", error);
        }
    }
}
