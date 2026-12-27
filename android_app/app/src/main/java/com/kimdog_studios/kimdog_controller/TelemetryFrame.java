package com.kimdog_studios.kimdog_controller;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

final class TelemetryFrame {
    final String game;
    final String note;
    final String feedState;
    final boolean feedConnected;
    final double rpm;
    final double maxRpm;
    final double speedKmh;
    final int gear;
    final Double throttle;
    final Double brake;
    final Double clutch;
    final Double steering;
    final Map<String, Double> extra;
    final List<Channel> nativeChannels;
    final Map<String, String> metadata;
    /** What the PC says the driver should be told at once. */
    final List<String> alerts = new java.util.ArrayList<>();

    /** The flag that is out, or empty. */
    final String flag;
    /** Sideways and forwards in g, not a number where the game does not send them. */
    final double gSide, gForward;
    /** Fuel a lap costs and how many are left, worked out by the PC. */
    final double fuelPerLap, lapsLeft;
    final String fuelUnit;
    /** The last wheel button pressed: a count that goes up with each, and which button. */
    long pressSequence;
    String pressKey = "", pressName = "";

    private TelemetryFrame(JSONObject telemetry, boolean includeAll) {
        JSONObject drive = telemetry.optJSONObject("drive");
        flag = drive == null || drive.isNull("flag") ? "" : drive.optString("flag", "");
        JSONArray forces = drive == null ? null : drive.optJSONArray("g_force");
        gSide = forces == null ? Double.NaN : forces.optDouble(0, Double.NaN);
        gForward = forces == null ? Double.NaN : forces.optDouble(1, Double.NaN);
        JSONObject fuel = drive == null ? null : drive.optJSONObject("fuel");
        fuelPerLap = fuel == null ? Double.NaN : fuel.optDouble("per_lap", Double.NaN);
        lapsLeft = fuel == null ? Double.NaN : fuel.optDouble("laps_left", Double.NaN);
        fuelUnit = fuel == null ? "" : fuel.optString("unit", "");

        game = telemetry.isNull("active_game") ? "" : telemetry.optString("active_game", "");
        note = telemetry.optString("note", "");
        JSONArray warnings = telemetry.optJSONArray("alerts");
        for (int i = 0; warnings != null && i < warnings.length(); i++) alerts.add(warnings.optString(i));
        feedState = telemetry.optString("feed_state", "waiting");
        feedConnected = telemetry.optBoolean("connected", false);
        rpm = telemetry.optDouble("rpm", Double.NaN);
        maxRpm = telemetry.optDouble("max_rpm", Double.NaN);
        speedKmh = telemetry.optDouble("speed_kmh", Double.NaN);
        gear = telemetry.has("gear") && !telemetry.isNull("gear")
                ? telemetry.optInt("gear", 0) : Integer.MIN_VALUE;

        JSONObject inputs = telemetry.optJSONObject("inputs");
        throttle = numberOrNull(inputs, "throttle");
        brake = numberOrNull(inputs, "brake");
        clutch = numberOrNull(inputs, "clutch");
        steering = numberOrNull(inputs, "steering");

        TreeMap<String, Double> extraValues = new TreeMap<>();
        JSONObject extraObject = telemetry.optJSONObject("extra");
        if (extraObject != null) {
            Iterator<String> keys = extraObject.keys();
            while (keys.hasNext()) {
                String key = keys.next();
                double value = extraObject.optDouble(key, Double.NaN);
                if (Double.isFinite(value) && (includeAll || isPriority(key))) extraValues.put(key, value);
            }
        }
        extra = Collections.unmodifiableMap(extraValues);

        ArrayList<Channel> channels = new ArrayList<>();
        JSONArray array = telemetry.optJSONArray("native_channels");
        if (array != null) {
            for (int i = 0; i < array.length(); i++) {
                JSONObject item = array.optJSONObject(i);
                if (item == null) continue;
                String id = item.optString("id", "Channel");
                String label = item.optString("label", id);
                if (!includeAll && !isPriority(label)) continue;
                String unit = item.optString("unit", "");
                double value = item.optDouble("value", Double.NaN);
                if (Double.isFinite(value)) channels.add(new Channel(id, label, unit, value));
            }
        }
        nativeChannels = Collections.unmodifiableList(channels);

        TreeMap<String, String> metadataValues = new TreeMap<>();
        JSONObject metadataObject = includeAll ? telemetry.optJSONObject("metadata") : null;
        if (metadataObject != null) {
            Iterator<String> keys = metadataObject.keys();
            while (keys.hasNext()) {
                String key = keys.next();
                metadataValues.put(key, metadataObject.optString(key, ""));
            }
        }
        metadata = Collections.unmodifiableMap(metadataValues);
    }

    static TelemetryFrame fromSnapshot(String json, boolean includeAll) throws JSONException {
        JSONObject snapshot = new JSONObject(json);
        JSONObject telemetry = snapshot.optJSONObject("telemetry");
        if (telemetry == null) throw new JSONException("Telemetry payload is missing");
        TelemetryFrame frame = new TelemetryFrame(telemetry, includeAll);
        JSONObject press = snapshot.optJSONObject("press");
        if (press != null) {
            frame.pressSequence = press.optLong("sequence");
            frame.pressKey = press.optString("device") + "|" + press.optInt("button");
            frame.pressName = "Button " + press.optInt("button") + " on " + press.optString("label");
        }
        return frame;
    }

    private static boolean isPriority(String label) {
        String value = label.toLowerCase(java.util.Locale.ROOT);
        return value.contains("time") || value.contains("lap") || value.contains("stage")
                || value.contains("sector") || value.contains("fuel") || value.contains("damage")
                || value.contains("flag") || value.contains("position") || value.contains("weather");
    }

    private static Double numberOrNull(JSONObject object, String key) {
        if (object == null || !object.has(key) || object.isNull(key)) return null;
        double number = object.optDouble(key, Double.NaN);
        return Double.isFinite(number) ? number : null;
    }

    static final class Channel {
        final String label;
        final String id;
        final String unit;
        final double value;

        Channel(String id, String label, String unit, double value) {
            this.id = id;
            this.label = label;
            this.unit = unit;
            this.value = value;
        }
    }
}
