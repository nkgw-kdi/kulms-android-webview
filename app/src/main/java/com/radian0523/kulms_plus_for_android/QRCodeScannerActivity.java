package com.radian0523.kulms_plus_for_android;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import androidx.activity.ComponentActivity;
import androidx.camera.core.CameraSelector;
import androidx.camera.core.ExperimentalGetImage;
import androidx.camera.core.ImageAnalysis;
import androidx.camera.core.ImageProxy;
import androidx.camera.core.Preview;
import androidx.camera.lifecycle.ProcessCameraProvider;
import androidx.camera.view.PreviewView;

import com.google.mlkit.vision.barcode.BarcodeScanner;
import com.google.mlkit.vision.barcode.BarcodeScannerOptions;
import com.google.mlkit.vision.barcode.BarcodeScanning;
import com.google.mlkit.vision.barcode.common.Barcode;
import com.google.mlkit.vision.common.InputImage;

import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** CameraX + ML Kit adapter that forwards otpauth QR payloads to Rust. */
public class QRCodeScannerActivity extends ComponentActivity {
    private static final String TAG = "QRCodeScanner";
    private static final int CAMERA_PERMISSION_REQUEST = 2001;

    private final ExecutorService analyzerExecutor = Executors.newSingleThreadExecutor();
    private PreviewView previewView;
    private TextView permissionView;
    private ProcessCameraProvider cameraProvider;
    private BarcodeScanner barcodeScanner;
    private boolean cameraProviderRequested;
    private boolean permissionRequested;
    private volatile boolean resultDelivered;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildUi();

        BarcodeScannerOptions options = new BarcodeScannerOptions.Builder()
                .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
                .build();
        barcodeScanner = BarcodeScanning.getClient(options);
    }

    @Override
    protected void onResume() {
        super.onResume();
        updatePermissionUi();
        if (hasCameraPermission()) {
            startCamera();
        } else if (!permissionRequested) {
            requestCameraPermission();
        }
    }

    @Override
    protected void onDestroy() {
        resultDelivered = true;
        analyzerExecutor.shutdownNow();
        if (cameraProvider != null) {
            cameraProvider.unbindAll();
        }
        if (barcodeScanner != null) {
            barcodeScanner.close();
        }
        super.onDestroy();
    }

    @Override
    public void onRequestPermissionsResult(
            int requestCode,
            String[] permissions,
            int[] grantResults
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode != CAMERA_PERMISSION_REQUEST) {
            return;
        }
        permissionRequested = true;
        boolean granted = grantResults.length > 0
                && grantResults[0] == PackageManager.PERMISSION_GRANTED;
        if (granted) {
            startCamera();
        } else {
            updatePermissionUi();
            Toast.makeText(this, R.string.totp_camera_permission, Toast.LENGTH_SHORT).show();
        }
    }

    private void buildUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.BLACK);
        root.setLayoutParams(new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
        ));

        LinearLayout toolbar = new LinearLayout(this);
        toolbar.setOrientation(LinearLayout.HORIZONTAL);
        toolbar.setGravity(Gravity.CENTER_VERTICAL);
        toolbar.setBackgroundColor(Color.argb(153, 0, 0, 0));
        toolbar.setLayoutParams(new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, dp(56)
        ));

        TextView title = new TextView(this);
        title.setText(R.string.totp_scan_qr);
        title.setTextColor(Color.WHITE);
        title.setTextSize(20f);
        title.setGravity(Gravity.CENTER_VERTICAL);
        toolbar.addView(title, new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.MATCH_PARENT, 1f
        ));

        TextView close = new TextView(this);
        close.setText(R.string.close);
        close.setTextColor(Color.WHITE);
        close.setTextSize(16f);
        close.setGravity(Gravity.CENTER);
        close.setPadding(dp(20), 0, dp(20), 0);
        close.setContentDescription(getString(R.string.close));
        close.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                finish();
            }
        });
        toolbar.addView(close, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.MATCH_PARENT
        ));
        root.addView(toolbar);

        previewView = new PreviewView(this);
        root.addView(previewView, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f
        ));

        permissionView = new TextView(this);
        permissionView.setText(R.string.totp_camera_permission);
        permissionView.setTextColor(Color.WHITE);
        permissionView.setTextSize(16f);
        permissionView.setGravity(Gravity.CENTER);
        permissionView.setPadding(dp(32), dp(32), dp(32), dp(32));
        permissionView.setBackgroundColor(Color.argb(153, 0, 0, 0));
        permissionView.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View view) {
                if (hasCameraPermission()) {
                    return;
                }
                if (permissionRequested
                        && !shouldShowRequestPermissionRationale(Manifest.permission.CAMERA)) {
                    openAppSettings();
                } else {
                    requestCameraPermission();
                }
            }
        });
        root.addView(permissionView, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f
        ));

        TextView guide = new TextView(this);
        guide.setText(R.string.totp_scan_guide);
        guide.setTextColor(Color.WHITE);
        guide.setTextSize(14f);
        guide.setGravity(Gravity.CENTER);
        guide.setPadding(dp(24), dp(12), dp(24), dp(48));
        guide.setBackgroundColor(Color.argb(153, 0, 0, 0));
        root.addView(guide, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ));

        setContentView(root);
    }

    private void updatePermissionUi() {
        boolean granted = hasCameraPermission();
        previewView.setVisibility(granted ? View.VISIBLE : View.INVISIBLE);
        permissionView.setVisibility(granted ? View.GONE : View.VISIBLE);
        if (!granted) {
            String message = getString(R.string.totp_camera_permission);
            if (permissionRequested && !shouldShowRequestPermissionRationale(Manifest.permission.CAMERA)) {
                message += "\nタップして設定を開く";
            }
            permissionView.setText(message);
        }
    }

    private boolean hasCameraPermission() {
        return checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED;
    }

    private void requestCameraPermission() {
        if (hasCameraPermission()) {
            return;
        }
        permissionRequested = true;
        requestPermissions(new String[]{Manifest.permission.CAMERA}, CAMERA_PERMISSION_REQUEST);
    }

    private void openAppSettings() {
        try {
            startActivity(new Intent(
                    Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.parse("package:" + getPackageName())
            ));
        } catch (Exception error) {
            Log.w(TAG, "Unable to open application settings", error);
        }
    }

    private void startCamera() {
        if (!hasCameraPermission() || cameraProviderRequested || isFinishing() || isDestroyed()) {
            return;
        }
        cameraProviderRequested = true;
        ProcessCameraProvider.getInstance(this).addListener(new Runnable() {
            @Override
            public void run() {
                if (isFinishing() || isDestroyed() || !hasCameraPermission()) {
                    return;
                }
                try {
                    cameraProvider = ProcessCameraProvider.getInstance(QRCodeScannerActivity.this).get();
                    Preview preview = new Preview.Builder().build();
                    preview.setSurfaceProvider(previewView.getSurfaceProvider());

                    ImageAnalysis analysis = new ImageAnalysis.Builder()
                            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                            .build();
                    analysis.setAnalyzer(analyzerExecutor, new QrAnalyzer());

                    cameraProvider.unbindAll();
                    cameraProvider.bindToLifecycle(
                            QRCodeScannerActivity.this,
                            CameraSelector.DEFAULT_BACK_CAMERA,
                            preview,
                            analysis
                    );
                } catch (Exception error) {
                    Log.e(TAG, "Unable to start camera", error);
                    permissionView.setText("カメラを起動できませんでした");
                    permissionView.setVisibility(View.VISIBLE);
                }
            }
        }, getMainExecutor());
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private final class QrAnalyzer implements ImageAnalysis.Analyzer {
        @ExperimentalGetImage
        @Override
        public void analyze(ImageProxy imageProxy) {
            if (imageProxy.getImage() == null) {
                imageProxy.close();
                return;
            }
            InputImage input = InputImage.fromMediaImage(
                    imageProxy.getImage(), imageProxy.getImageInfo().getRotationDegrees()
            );
            barcodeScanner.process(input)
                    .addOnSuccessListener(new com.google.android.gms.tasks.OnSuccessListener<List<Barcode>>() {
                        @Override
                        public void onSuccess(List<Barcode> barcodes) {
                            if (resultDelivered || barcodes == null) {
                                return;
                            }
                            for (Barcode barcode : barcodes) {
                                if (barcode.getFormat() != Barcode.FORMAT_QR_CODE) {
                                    continue;
                                }
                                String value = barcode.getRawValue();
                                if (value != null
                                        && value.regionMatches(true, 0, "otpauth://", 0, 10)) {
                                    resultDelivered = true;
                                    deliverQr(value);
                                    break;
                                }
                            }
                        }
                    })
                    .addOnCompleteListener(new com.google.android.gms.tasks.OnCompleteListener<List<Barcode>>() {
                        @Override
                        public void onComplete(com.google.android.gms.tasks.Task<List<Barcode>> task) {
                            imageProxy.close();
                        }
                    });
        }
    }

    private void deliverQr(final String value) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (isFinishing() || isDestroyed()) {
                    return;
                }
                setResult(RESULT_OK, new Intent().putExtra("value", value));
                finish();
            }
        });
    }
}
