package com.radian0523.kulms_plus_for_android.background;

import android.app.job.JobParameters;
import android.app.job.JobService;
import android.util.Log;

import com.radian0523.kulms_plus_for_android.RustBridge;
import com.radian0523.kulms_plus_for_android.SessionCookies;
import com.radian0523.kulms_plus_for_android.notification.NotificationAdapter;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * Short-lived background synchronization in the dedicated {@code :sync}
 * process. It has no Activity, WebView, Compose or foreground service.
 */
public class AssignmentSyncJobService extends JobService {
    private static final String TAG = "AssignmentSyncJob";
    private Thread worker;

    @Override
    public boolean onStartJob(final JobParameters params) {
        worker = new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    if (SessionCookies.get(AssignmentSyncJobService.this) == null) {
                        Log.d(TAG, "No LMS session cookie; skipping background sync");
                        return;
                    }
                    // Initialize the Rust core lazily so a wake-up with no
                    // logged-in session does not load it at all.
                    RustBridge.initialize(AssignmentSyncJobService.this);
                    String command = RustBridge.backgroundSync();
                    if (command != null && !command.isEmpty()) {
                        JSONObject value = new JSONObject(command);
                        if (!value.has("error")) {
                            NotificationAdapter.apply(
                                    AssignmentSyncJobService.this, value
                            );
                        } else {
                            String error = value.optString("error");
                            Log.d(TAG, "Background sync skipped: " + error);
                            if (error.contains("セッション") || error.contains("ログイン")) {
                                NotificationAdapter.showSessionExpired(
                                        AssignmentSyncJobService.this
                                );
                            }
                        }
                    }
                } catch (JSONException | RuntimeException | UnsatisfiedLinkError error) {
                    Log.w(TAG, "Background sync failed", error);
                } finally {
                    jobFinished(params, false);
                }
            }
        }, "kulms-background-sync");
        worker.start();
        return true;
    }

    @Override
    public boolean onStopJob(JobParameters params) {
        if (worker != null) {
            worker.interrupt();
            worker = null;
        }
        // Retry later if Android stops the job (for example due to battery
        // constraints).
        return true;
    }
}
