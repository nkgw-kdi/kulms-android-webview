package com.radian0523.kulms_plus_for_android.background;

import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.content.ComponentName;
import android.content.Context;
import android.content.SharedPreferences;
import android.util.Log;

/**
 * Schedules a non-resident, periodic LMS sync.
 *
 * <p>This deliberately uses JobScheduler instead of a foreground service. The
 * {@code :sync} process starts only when the job runs, performs HTTP requests,
 * schedules notifications, and is then reclaimable by Android.</p>
 */
public final class BackgroundScheduler {
    public static final int JOB_ID = 7301;
    public static final long DEFAULT_INTERVAL_MINUTES = 30L;
    public static final long MIN_INTERVAL_MINUTES = 15L;
    public static final long MAX_INTERVAL_MINUTES = 24L * 60L;
    private static final long FLEX_MILLIS = 5L * 60L * 1000L;
    private static final String TAG = "BackgroundScheduler";
    private static final String SETTINGS_PREFS = "kulms_settings";
    private static final String ENABLED_KEY = "backgroundSyncEnabled";
    private static final String INTERVAL_KEY = "backgroundSyncIntervalMinutes";

    private BackgroundScheduler() {
    }

    /** Reads the Rust-owned settings and applies them to JobScheduler. */
    public static void schedule(Context context) {
        SharedPreferences preferences = context.getApplicationContext()
                .getSharedPreferences(SETTINGS_PREFS, Context.MODE_PRIVATE);
        boolean enabled = preferences.getBoolean(ENABLED_KEY, true);
        long intervalMinutes = parseInterval(
                preferences.getString(INTERVAL_KEY, null)
        );
        configure(context, enabled, intervalMinutes);
    }

    public static void configure(Context context, boolean enabled, long intervalMinutes) {
        Context appContext = context.getApplicationContext();
        JobScheduler scheduler = (JobScheduler)
                appContext.getSystemService(Context.JOB_SCHEDULER_SERVICE);
        if (scheduler == null) {
            return;
        }

        // Cancel first so an interval change replaces the existing periodic job
        // instead of leaving the old timing in place.
        scheduler.cancel(JOB_ID);
        if (!enabled) {
            return;
        }

        long minutes = Math.max(MIN_INTERVAL_MINUTES,
                Math.min(MAX_INTERVAL_MINUTES, intervalMinutes));
        long intervalMillis = minutes * 60L * 1000L;
        long flexMillis = Math.min(FLEX_MILLIS, intervalMillis / 3L);

        ComponentName component = new ComponentName(
                appContext, AssignmentSyncJobService.class
        );
        JobInfo job = new JobInfo.Builder(JOB_ID, component)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .setPeriodic(intervalMillis, flexMillis)
                .build();
        int result = scheduler.schedule(job);
        if (result != JobScheduler.RESULT_SUCCESS) {
            Log.w(TAG, "Unable to schedule background assignment sync: " + result);
        }
    }

    public static void cancel(Context context) {
        JobScheduler scheduler = (JobScheduler)
                context.getApplicationContext().getSystemService(Context.JOB_SCHEDULER_SERVICE);
        if (scheduler != null) {
            scheduler.cancel(JOB_ID);
        }
    }

    private static long parseInterval(String raw) {
        if (raw == null) {
            return DEFAULT_INTERVAL_MINUTES;
        }
        try {
            long value = Long.parseLong(raw);
            if (value >= MIN_INTERVAL_MINUTES && value <= MAX_INTERVAL_MINUTES) {
                return value;
            }
        } catch (NumberFormatException ignored) {
            // Fall through to the default.
        }
        return DEFAULT_INTERVAL_MINUTES;
    }
}
