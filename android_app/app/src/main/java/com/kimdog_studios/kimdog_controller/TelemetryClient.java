package com.kimdog_studios.kimdog_controller;

import android.os.SystemClock;

import org.json.JSONException;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.atomic.AtomicBoolean;

final class TelemetryClient implements Runnable {
    interface Listener {
        void onFrame(TelemetryFrame frame);
        void onConnectionState(String message, boolean connected);
        boolean wantsAllTelemetry();
    }

    private final String baseUrl;
    private final Listener listener;
    private final AtomicBoolean stopped = new AtomicBoolean(false);
    private volatile HttpURLConnection activeConnection;
    private Thread worker;

    TelemetryClient(String baseUrl, Listener listener) {
        String normalized = baseUrl == null ? "" : baseUrl.trim();
        while (normalized.endsWith("/")) normalized = normalized.substring(0, normalized.length() - 1);
        this.baseUrl = normalized;
        this.listener = listener;
    }

    synchronized void start() {
        if (worker != null) return;
        worker = new Thread(this, "kimdog-android-telemetry");
        worker.setDaemon(true);
        worker.start();
    }

    void stop() {
        stopped.set(true);
        HttpURLConnection connection = activeConnection;
        if (connection != null) connection.disconnect();
        Thread thread = worker;
        if (thread != null) thread.interrupt();
    }

    @Override
    public void run() {
        long retryDelay = 500;
        while (!stopped.get()) {
            try {
                fetchSnapshot();
                streamEvents();
                retryDelay = 500;
            } catch (IOException | JSONException error) {
                if (stopped.get()) break;
                listener.onConnectionState("Reconnecting to PC…", false);
                SystemClock.sleep(retryDelay);
                retryDelay = Math.min(retryDelay * 2, 8000);
            }
        }
    }

    private void fetchSnapshot() throws IOException, JSONException {
        HttpURLConnection connection = open("/api/telemetry", 4000, 6000);
        try {
            if (connection.getResponseCode() != HttpURLConnection.HTTP_OK) {
                throw new IOException("The PC returned HTTP " + connection.getResponseCode());
            }
            StringBuilder body = new StringBuilder(4096);
            try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                    connection.getInputStream(), StandardCharsets.UTF_8))) {
                char[] buffer = new char[4096];
                int count;
                while ((count = reader.read(buffer)) != -1) body.append(buffer, 0, count);
            }
            listener.onFrame(TelemetryFrame.fromSnapshot(body.toString(), listener.wantsAllTelemetry()));
        } finally {
            connection.disconnect();
            activeConnection = null;
        }
    }

    private void streamEvents() throws IOException, JSONException {
        HttpURLConnection connection = open("/api/telemetry/events", 4000, 45000);
        connection.setRequestProperty("Accept", "text/event-stream");
        try {
            if (connection.getResponseCode() != HttpURLConnection.HTTP_OK) {
                throw new IOException("The telemetry stream returned HTTP " + connection.getResponseCode());
            }
            listener.onConnectionState("Connected to KimDog Controller", true);
            try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                    connection.getInputStream(), StandardCharsets.UTF_8), 16384)) {
                String line;
                while (!stopped.get() && (line = reader.readLine()) != null) {
                    if (!line.startsWith("data:")) continue;
                    String payload = line.substring(5).trim();
                    if (!payload.isEmpty()) listener.onFrame(TelemetryFrame.fromSnapshot(payload, listener.wantsAllTelemetry()));
                }
            }
            if (!stopped.get()) throw new IOException("Telemetry stream ended");
        } finally {
            connection.disconnect();
            activeConnection = null;
        }
    }

    private HttpURLConnection open(String path, int connectTimeout, int readTimeout) throws IOException {
        if (baseUrl.isEmpty()) throw new IOException("Enter your PC dashboard address");
        HttpURLConnection connection = (HttpURLConnection) new URL(baseUrl + path).openConnection();
        connection.setRequestMethod("GET");
        connection.setConnectTimeout(connectTimeout);
        connection.setReadTimeout(readTimeout);
        connection.setUseCaches(false);
        connection.setRequestProperty("Cache-Control", "no-cache");
        activeConnection = connection;
        return connection;
    }
}
