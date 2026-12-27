package com.kimdog_studios.kimdog_controller;

import android.Manifest;
import android.app.Activity;
import android.app.Dialog;
import android.content.pm.PackageManager;
import android.hardware.Camera;
import android.net.Uri;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

/**
 * Reads the pairing QR code from the camera. The original camera interface is deprecated but
 * works on every Android this app runs on, with no further libraries.
 */
@SuppressWarnings("deprecation")
final class QrScan {
    private static final int REQUEST = 41;

    /** What the PC's code holds. */
    static final class Found {
        final String address, code;

        private Found(String address, String code) {
            this.address = address;
            this.code = code;
        }
    }

    interface Done { void found(Found found); }

    private static Look waitingLook;
    private static Done waiting;

    static void open(Activity activity, Look look, Done done) {
        if (activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            waitingLook = look;
            waiting = done;
            activity.requestPermissions(new String[]{Manifest.permission.CAMERA}, REQUEST);
            return;
        }
        show(activity, look, done);
    }

    static void permissionAnswered(Activity activity, int request, int[] results) {
        if (request != REQUEST || waiting == null) return;
        Done done = waiting;
        waiting = null;
        if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) show(activity, waitingLook, done);
        else Toast.makeText(activity, "The camera is needed to scan. You can type the code instead.", Toast.LENGTH_LONG).show();
    }

    /** Null for any code that is not one of this app's. */
    private static Found read(String text) {
        Uri link = Uri.parse(text);
        if (!"kimdog".equals(link.getScheme()) || !"pair".equals(link.getAuthority())) return null;
        String host = link.getQueryParameter("host"), port = link.getQueryParameter("port"), code = link.getQueryParameter("code");
        // Only an address on this network's own ranges, and only digits where digits belong.
        if (host == null || !host.matches("(10\\.|192\\.168\\.|172\\.(1[6-9]|2\\d|3[01])\\.)[0-9.]+")) return null;
        if (port == null || !port.matches("\\d{2,5}") || code == null || !code.matches("\\d{6}")) return null;
        return new Found("http://" + host + ":" + port, code);
    }

    private static void show(Activity activity, Look look, Done done) {
        Dialog dialog = new Dialog(activity, android.R.style.Theme_Black_NoTitleBar_Fullscreen);
        FrameLayout frame = new FrameLayout(activity);
        SurfaceView preview = new SurfaceView(activity);
        frame.addView(preview, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
        LinearLayout foot = new LinearLayout(activity);
        foot.setOrientation(LinearLayout.VERTICAL);
        foot.setGravity(Gravity.CENTER_HORIZONTAL);
        foot.setPadding(look.dp(20), look.dp(14), look.dp(20), look.dp(20));
        foot.setBackgroundColor(0xaa000000);
        foot.addView(look.text(activity, "Point the camera at the QR code on your PC.", 15, 0xffffffff, look.semi));
        TextView cancel = look.text(activity, "Cancel", 14, 0xffffffff, look.semi);
        cancel.setPadding(look.dp(28), look.dp(12), look.dp(28), look.dp(12));
        cancel.setBackground(look.box(0x33ffffff, 0, 8));
        cancel.setOnClickListener(v -> dialog.dismiss());
        LinearLayout.LayoutParams under = new LinearLayout.LayoutParams(-2, -2);
        under.topMargin = look.dp(10);
        foot.addView(cancel, under);
        frame.addView(foot, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));
        dialog.setContentView(frame);

        // The camera and the reading of its pictures stay off the screen's thread.
        HandlerThread thread = new HandlerThread("kimdog-qr");
        thread.start();
        Handler worker = new Handler(thread.getLooper()), main = new Handler(Looper.getMainLooper());
        Camera[] camera = new Camera[1];
        boolean[] finished = new boolean[1];

        Runnable close = () -> {
            if (camera[0] == null) return;
            camera[0].setPreviewCallback(null);
            camera[0].stopPreview();
            camera[0].release();
            camera[0] = null;
        };
        preview.getHolder().addCallback(new SurfaceHolder.Callback() {
            @Override public void surfaceCreated(SurfaceHolder holder) {
                int rotation = activity.getWindowManager().getDefaultDisplay().getRotation();
                worker.post(() -> {
                    try {
                        int id = 0;
                        Camera.CameraInfo info = new Camera.CameraInfo();
                        for (int i = 0; i < Camera.getNumberOfCameras(); i++) {
                            Camera.getCameraInfo(i, info);
                            if (info.facing == Camera.CameraInfo.CAMERA_FACING_BACK) { id = i; break; }
                        }
                        Camera.getCameraInfo(id, info);
                        Camera open = Camera.open(id);
                        camera[0] = open;
                        int degrees = rotation == Surface.ROTATION_90 ? 90 : rotation == Surface.ROTATION_180 ? 180 : rotation == Surface.ROTATION_270 ? 270 : 0;
                        boolean front = info.facing == Camera.CameraInfo.CAMERA_FACING_FRONT;
                        int turn = front ? (360 - (info.orientation + degrees) % 360) % 360 : (info.orientation - degrees + 360) % 360;
                        open.setDisplayOrientation(turn);

                        Camera.Parameters settings = open.getParameters();
                        Camera.Size size = settings.getPreviewSize();
                        for (Camera.Size one : settings.getSupportedPreviewSizes()) {
                            if (Math.abs(one.width - 1280) < Math.abs(size.width - 1280)) size = one;
                        }
                        settings.setPreviewSize(size.width, size.height);
                        if (settings.getSupportedFocusModes().contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) {
                            settings.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
                        }
                        open.setParameters(settings);

                        // Keep the picture's shape, so the code is not stretched on screen.
                        final float shape = turn % 180 == 0 ? size.width / (float) size.height : size.height / (float) size.width;
                        main.post(() -> {
                            int width = frame.getWidth(), height = frame.getHeight();
                            if (width == 0 || height == 0) return;
                            int fitted = Math.min(width, Math.round(height * shape));
                            preview.setLayoutParams(new FrameLayout.LayoutParams(fitted, Math.round(fitted / shape), Gravity.CENTER));
                        });

                        open.setPreviewDisplay(holder);
                        final int wide = size.width, tall = size.height;
                        QRCodeReader reader = new QRCodeReader();
                        open.setPreviewCallback((data, from) -> {
                            if (finished[0]) return;
                            Found found;
                            try {
                                found = read(reader.decode(new BinaryBitmap(new HybridBinarizer(
                                        new PlanarYUVLuminanceSource(data, wide, tall, 0, 0, wide, tall, false)))).getText());
                            } catch (Exception nothingInView) {
                                return;
                            }
                            if (found == null) return;
                            finished[0] = true;
                            main.post(() -> {
                                dialog.dismiss();
                                done.found(found);
                            });
                        });
                        open.startPreview();
                    } catch (Exception unavailable) {
                        main.post(() -> {
                            dialog.dismiss();
                            Toast.makeText(activity, "The camera could not be opened. Type the code instead.", Toast.LENGTH_LONG).show();
                        });
                    }
                });
            }

            @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}

            @Override public void surfaceDestroyed(SurfaceHolder holder) {
                worker.post(close);
            }
        });
        dialog.setOnDismissListener(gone -> {
            worker.post(close);
            thread.quitSafely();
        });
        dialog.show();
    }
}
