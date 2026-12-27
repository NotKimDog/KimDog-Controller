package com.kimdog_studios.kimdog_controller;

import android.os.Handler;
import android.os.HandlerThread;
import android.os.Process;
import android.os.SystemClock;

import org.json.JSONException;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Listens to the PC. One thread only reads the connection and keeps the newest update; a second
 * decodes it no more often than the screen needs, so a fast game cannot swamp a slow tablet.
 */
final class TelemetryClient implements Runnable {
    interface Listener {
        void onFrame(TelemetryFrame frame);
        void onConnectionState(boolean connected);
    }

    /** The most lists of channels a second: every screen refresh. Driving updates are never held back. */
    private static final int DATA_HZ = 60;
    /** The PC says something at least every 5 seconds; twice that in silence means the link is dead. */
    private static final int SILENCE_MS = 12000;

    private final String baseUrl;
    private final Listener listener;
    private final AtomicBoolean stopped = new AtomicBoolean(false);
    private final AtomicReference<String> newest = new AtomicReference<>();
    private final AtomicBoolean queued = new AtomicBoolean(false);
    private volatile HttpURLConnection activeConnection;
    private volatile boolean everything;
    private volatile long decodedAt, decodeCost;
    private HandlerThread decoder;
    private Handler decode;
    private Thread worker;

    TelemetryClient(String baseUrl, Listener listener) {
        this.baseUrl = baseUrl;
        this.listener = listener;
    }

    synchronized void start() {
        if (worker != null) return;
        decoder = new HandlerThread("kimdog-decode", Process.THREAD_PRIORITY_DEFAULT);
        decoder.start();
        decode = new Handler(decoder.getLooper());
        worker = new Thread(this, "kimdog-telemetry");
        worker.setDaemon(true);
        worker.start();
    }

    void stop() {
        stopped.set(true);
        drop();
        if (worker != null) worker.interrupt();
        if (decoder != null) decoder.quit();
    }

    /** Ask for every channel (the Data page) or only what the dashboard draws. */
    void wantEverything(boolean wanted) {
        if (everything == wanted) return;
        everything = wanted;
        drop();
    }

    private void drop() {
        HttpURLConnection connection = activeConnection;
        if (connection != null) connection.disconnect();
    }

    @Override public void run() {
        long retryDelay = 250;
        while (!stopped.get()) {
            boolean asked = everything;
            boolean[] reached = {false};
            try {
                stream(asked, reached);
            } catch (IOException | RuntimeException error) {
                // Closing the connection to change what is asked for also lands here.
            }
            if (stopped.get()) break;
            if (asked != everything) continue;
            listener.onConnectionState(false);
            retryDelay = reached[0] ? 250 : Math.min(retryDelay * 2, 2000);
            SystemClock.sleep(retryDelay);
        }
    }

    private void stream(boolean asked, boolean[] reached) throws IOException {
        // Older PC apps ignore what follows the "?" and send everything, which still works.
        String path = "/api/telemetry/events?" + (asked ? "hz=" + DATA_HZ : "slim=1");
        HttpURLConnection connection = (HttpURLConnection) new URL(baseUrl + path).openConnection();
        connection.setConnectTimeout(3000);
        connection.setReadTimeout(SILENCE_MS);
        connection.setUseCaches(false);
        connection.setRequestProperty("Accept", "text/event-stream");
        activeConnection = connection;
        try {
            if (connection.getResponseCode() != HttpURLConnection.HTTP_OK) throw new IOException("HTTP " + connection.getResponseCode());
            reached[0] = true;
            listener.onConnectionState(true);
            try (BufferedReader reader = new BufferedReader(new InputStreamReader(connection.getInputStream(), StandardCharsets.UTF_8), 16384)) {
                String line;
                while (!stopped.get() && asked == everything && (line = reader.readLine()) != null) {
                    if (line.startsWith("data:")) keep(line.substring(5));
                }
            }
        } finally {
            connection.disconnect();
            activeConnection = null;
        }
    }

    private void keep(String payload) {
        newest.set(payload);
        if (!queued.compareAndSet(false, true)) return;
        // A second timer on the Data page would beat against the PC's and make numbers stutter, so it
        // only waits when decoding is taking most of the time.
        long wait = decodedAt + (everything ? decodeCost * 2 : 0) - SystemClock.uptimeMillis();
        decode.postDelayed(this::decodeNewest, Math.max(0, wait));
    }

    private void decodeNewest() {
        queued.set(false);
        String payload = newest.getAndSet(null);
        if (payload == null || stopped.get()) return;
        decodedAt = SystemClock.uptimeMillis();
        try {
            listener.onFrame(TelemetryFrame.fromSnapshot(payload, everything));
            decodeCost = SystemClock.uptimeMillis() - decodedAt;
        } catch (JSONException damaged) {
            // The next update replaces it.
        }
    }
}
