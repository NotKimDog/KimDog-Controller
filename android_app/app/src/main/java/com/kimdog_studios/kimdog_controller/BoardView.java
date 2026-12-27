package com.kimdog_studios.kimdog_controller;

import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.View;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The Drive layouts other than Race: tyres and brakes, lap times, the engine, a map drawn from
 * where the car has been, and one the driver fills in. Only what the game sends is shown.
 */
final class BoardView extends View {
    private static final int LIGHTS = 18, CUSTOM_TILES = 6, MOST_POINTS = 4000;
    private static final Pattern NAMED = Pattern.compile("^(.*) \\(([^()]*)\\)$");
    private static final String[] BUILT_IN = {"Speed", "Gear", "RPM"};
    private static final String[] CUSTOM_START = {"Speed", "Gear", "RPM", "fuel", "race position", "last lap time"};
    private static final String[] CORNERS = {"front left", "front right", "rear left", "rear right"};
    private static final String NONE = "—";

    /** Where the car has been in this game, kept while moving between layouts. */
    private static final List<float[]> trail = new ArrayList<>();
    private static String trailGame = "";

    private final Look look;
    private final String layout;
    private final double shiftAt;
    private final SharedPreferences preferences;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF box = new RectF();
    private final Path path = new Path();
    private final Paint.FontMetrics metrics = new Paint.FontMetrics();
    /** Every value the game sends, by its name in lower case. */
    private final Map<String, Units.Reading> readings = new TreeMap<>();
    private final RectF[] customBoxes = new RectF[CUSTOM_TILES];
    /** The tiles of a dashboard drawn on the PC, or null for a built-in layout. */
    private final JSONArray designed;
    private final boolean mapped;
    /** The last few forces, newest last. */
    private final List<float[]> forces = new ArrayList<>();
    private float hardest;
    private TelemetryFrame frame;
    private Units units;
    private boolean fresh, notRacing;
    private float downX, downY;

    BoardView(Context context, Look look, String layout, double shiftAt, SharedPreferences preferences, JSONArray designed) {
        super(context);
        this.designed = designed;
        boolean map = layout.equals("Map");
        for (int i = 0; designed != null && i < designed.length(); i++) {
            JSONObject tile = designed.optJSONObject(i);
            if (tile != null && tile.optString("kind").equals("map")) map = true;
        }
        mapped = map;
        this.look = look;
        this.layout = layout;
        this.shiftAt = shiftAt;
        this.preferences = preferences;
        for (int i = 0; i < CUSTOM_TILES; i++) customBoxes[i] = new RectF();
        setContentDescription(layout + " dashboard");
    }

    void show(TelemetryFrame next, boolean isFresh, Units shown) {
        if (next == frame && isFresh == fresh && shown == units) return;
        frame = next;
        fresh = isFresh;
        units = shown;
        readings.clear();
        notRacing = false;
        if (next != null) {
            for (Map.Entry<String, Double> entry : next.extra.entrySet()) {
                Matcher named = NAMED.matcher(entry.getKey());
                if (named.matches()) keep(named.group(1), entry.getValue(), named.group(2));
                else keep(entry.getKey(), entry.getValue(), "");
            }
            for (TelemetryFrame.Channel channel : next.nativeChannels) keep(channel.label, channel.value, channel.unit);
            // Forza sends a zero position and lap when there is no race to have them in.
            Units.Reading place = readings.get("race position");
            notRacing = place != null && place.value <= 0;
            if (notRacing) {
                keep("Race position", Double.NaN, "");
                if (readings.containsKey("lap number")) keep("Lap number", Double.NaN, "");
            }
            if (mapped) follow(next.game);
            if (isFresh && Double.isFinite(next.gSide) && Double.isFinite(next.gForward)) {
                forces.add(new float[]{(float) next.gSide, (float) next.gForward});
                if (forces.size() > 40) forces.remove(0);
                hardest = Math.max(hardest, (float) Math.hypot(next.gSide, next.gForward));
            }
        }
        invalidate();
    }

    private void keep(String name, double value, String unit) {
        if (unit.equals("K")) {
            value -= 273.15;
            unit = "°C";
        } else if (unit.equals("0–1")) {
            value *= 100;
            unit = "%";
        } else if (unit.equals("graphics") || unit.equals("raw")) {
            // Says which of a game's two sources this came from, not what it is measured in,
            // and must not take the place of the reading that has a unit.
            name += " " + unit;
            unit = "";
        } else if (unit.equals("ms")) {
            value /= 1000;
            unit = "s";
        }
        readings.put(name.toLowerCase(Locale.ROOT), units.show(name, value, unit));
    }

    private Units.Reading find(String... names) {
        for (String name : names) {
            Units.Reading reading = readings.get(name);
            if (reading != null) return reading;
        }
        return null;
    }

    private void follow(String game) {
        if (!game.equals(trailGame)) {
            trail.clear();
            trailGame = game;
        }
        Units.Reading x = find("position x", "car 1 position x", "truck position x");
        Units.Reading z = find("position z", "car 1 position z", "truck position z");
        if (x == null || z == null || (x.value == 0 && z.value == 0)) return;
        float[] here = {(float) x.value, (float) z.value};
        float[] last = trail.isEmpty() ? null : trail.get(trail.size() - 1);
        if (last != null && Math.hypot(here[0] - last[0], here[1] - last[1]) < 3) return;
        trail.add(here);
        if (trail.size() > MOST_POINTS) trail.remove(0);
    }

    // ----- Writing values -----

    private static String number(double value) {
        double size = Math.abs(value);
        return size >= 100 || value == Math.rint(value) ? String.valueOf(Math.round(value))
                : String.format(Locale.getDefault(), size >= 10 ? "%.1f" : "%.2f", value);
    }

    private static String of(Units.Reading reading) {
        return reading == null || !Double.isFinite(reading.value) ? NONE : number(reading.value);
    }

    /** Why a value is missing: nothing has arrived at all, or the game does not have it. */
    private String missing() { return readings.isEmpty() ? "Waiting for data" : "Not sent by this game"; }

    private String unitOf(Units.Reading reading) {
        if (reading == null) return missing();
        return Double.isFinite(reading.value) ? reading.unit : "Not in a race";
    }

    private static String withUnit(Units.Reading reading) {
        return reading == null ? NONE : number(reading.value) + (reading.unit.isEmpty() ? "" : " " + reading.unit);
    }

    private static String time(Units.Reading reading) {
        if (reading == null || reading.value <= 0 || reading.value > 86400) return NONE;
        int minutes = (int) (reading.value / 60);
        return String.format(Locale.getDefault(), "%d:%06.3f", minutes, reading.value - minutes * 60);
    }

    private String speed() {
        if (frame == null || !Double.isFinite(frame.speedKmh)) return NONE;
        double speed = units.distance.equals("mi") ? frame.speedKmh / 1.609344 : frame.speedKmh;
        return String.valueOf(Math.round(Math.abs(speed)));
    }

    private String gear() {
        if (frame == null || frame.gear == Integer.MIN_VALUE) return NONE;
        return frame.gear < 0 ? "R" : frame.gear == 0 ? "N" : String.valueOf(frame.gear);
    }

    private String rpm() {
        return frame == null || !Double.isFinite(frame.rpm) ? NONE : String.valueOf(Math.round(frame.rpm));
    }

    private double revs() {
        if (frame == null || !Double.isFinite(frame.rpm) || !Double.isFinite(frame.maxRpm) || frame.maxRpm <= 0) return 0;
        return Math.max(0, Math.min(1, frame.rpm / frame.maxRpm));
    }

    // ----- Drawing -----

    @Override protected void onDraw(Canvas canvas) {
        if (units == null) return;
        float width = getWidth(), height = getHeight(), gap = look.dp(10);
        boolean redline = fresh && revs() >= shiftAt;
        boolean flash = redline && (SystemClock.uptimeMillis() / 110) % 2 == 0;
        float bar = Math.min(height * 0.07f, look.dp(42));
        float top = bar + gap;
        boolean wide = width > height;
        if (designed != null) {
            drawDesigned(canvas, width, height, gap, flash);
            if (redline) postInvalidateDelayed(110);
            return;
        }
        revBar(canvas, 0, 0, width, bar, flash);
        if (layout.equals("Strategy")) strategy(canvas, top, width, height, gap, wide);
        else if (layout.equals("Tyres")) tyres(canvas, top, width, height, gap);
        else if (layout.equals("Timing")) timing(canvas, top, width, height, gap, wide);
        else if (layout.equals("Engine")) engine(canvas, top, width, height, gap, wide);
        else if (layout.equals("Map")) map(canvas, top, width, height, gap, wide);
        else if (layout.equals("Truck")) truck(canvas, top, width, height, gap, wide);
        else custom(canvas, top, width, height, gap, wide);
        if (redline) postInvalidateDelayed(110);
    }

    private void revBar(Canvas canvas, float left, float top, float width, float height, boolean flash) {
        float gap = look.dp(3), each = (width - gap * (LIGHTS - 1)) / LIGHTS;
        int lit = fresh ? (int) Math.round(revs() * LIGHTS) : 0;
        for (int i = 0; i < LIGHTS; i++) {
            int colour = i >= LIGHTS * 0.83f ? look.danger : i >= LIGHTS * 0.62f ? look.warning : look.live;
            paint.setColor(flash ? look.danger : i < lit ? colour : look.raised);
            box.set(left + i * (each + gap), top, left + i * (each + gap) + each, top + height);
            canvas.drawRoundRect(box, look.dp(4), look.dp(4), paint);
        }
    }

    private void panel(Canvas canvas, float left, float top, float right, float bottom) {
        box.set(left, top, right, bottom);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(look.surface);
        canvas.drawRoundRect(box, look.dp(16), look.dp(16), paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(look.dp(1.2f));
        paint.setColor(look.stroke);
        canvas.drawRoundRect(box, look.dp(16), look.dp(16), paint);
        paint.setStyle(Paint.Style.FILL);
    }

    private void write(Canvas canvas, String value, float x, float middle, float size, float room, int colour, Typeface face) {
        paint.setTypeface(face);
        paint.setTextSize(size);
        float measured = paint.measureText(value);
        if (measured > room) paint.setTextSize(size * room / measured);
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setColor(colour);
        paint.getFontMetrics(metrics);
        canvas.drawText(value, x, middle - (metrics.ascent + metrics.descent) / 2, paint);
    }

    private void tile(Canvas canvas, float left, float top, float right, float bottom, String label, String value, String note) {
        panel(canvas, left, top, right, bottom);
        float x = (left + right) / 2, tall = bottom - top, room = right - left - look.dp(16);
        boolean none = value.equals(NONE);
        write(canvas, label.toUpperCase(Locale.getDefault()), x, top + tall * 0.17f, Math.min(tall * 0.12f, look.dp(16)), room, look.muted, look.semi);
        write(canvas, value, x, top + tall * 0.53f, Math.min(tall * (none ? 0.2f : 0.46f), look.dp(none ? 40 : 130)), room,
                fresh && !none ? look.text : look.muted, look.mono);
        write(canvas, note, x, top + tall * 0.85f, Math.min(tall * 0.11f, look.dp(15)), room, look.muted, look.regular);
    }

    /** One tile of an evenly divided area, counting across then down. */
    private RectF cell(RectF into, int index, int columns, int rows, float left, float top, float right, float bottom, float gap) {
        float w = (right - left - gap * (columns - 1)) / columns, h = (bottom - top - gap * (rows - 1)) / rows;
        float x = left + (index % columns) * (w + gap), y = top + (index / columns) * (h + gap);
        into.set(x, y, x + w, y + h);
        return into;
    }

    private void grid(Canvas canvas, String[][] tiles, int columns, float left, float top, float right, float bottom, float gap) {
        int rows = (tiles.length + columns - 1) / columns;
        RectF at = new RectF();
        for (int i = 0; i < tiles.length; i++) {
            cell(at, i, columns, rows, left, top, right, bottom, gap);
            tile(canvas, at.left, at.top, at.right, at.bottom, tiles[i][0], tiles[i][1], tiles[i][2]);
        }
    }

    private Units.Reading corner(String corner, String... parts) {
        for (String part : parts) {
            Units.Reading reading = readings.get(corner + part);
            if (reading != null) return reading;
        }
        return null;
    }

    private void tyres(Canvas canvas, float top, float width, float height, float gap) {
        RectF at = new RectF();
        for (int i = 0; i < 4; i++) {
            String corner = CORNERS[i];
            Units.Reading heat = corner(corner, " tyre core temperature", " tyre temperature", " tyre middle temperature",
                    " tyre centre temperature", " tyre surface temperature", " tyre carcass temperature");
            Units.Reading pressure = corner(corner, " tyre pressure", " tyre pressure graphics");
            Units.Reading brake = corner(corner, " brake temperature", " brake surface temperature");
            Units.Reading wear = corner(corner, " tyre wear");
            cell(at, i, 2, 2, 0, top, width, height, gap);
            panel(canvas, at.left, at.top, at.right, at.bottom);
            float x = at.centerX(), tall = at.height(), room = at.width() - look.dp(20);
            write(canvas, corner.toUpperCase(Locale.getDefault()), x, at.top + tall * 0.14f, Math.min(tall * 0.1f, look.dp(16)), room, look.muted, look.semi);
            Units.Reading[] across = across(corner);
            if (across != null) {
                String[] parts = {"Inner", "Middle", "Outer"};
                float each = room / 3;
                for (int part = 0; part < 3; part++) {
                    // Laid out as the tyre sits on the car: the outer edge is away from the middle.
                    int which = corner.endsWith("left") ? 2 - part : part;
                    float middle = x - room / 2 + each * part + each / 2;
                    write(canvas, number(across[which].value) + across[which].unit, middle, at.top + tall * 0.43f,
                            Math.min(tall * 0.22f, look.dp(56)), each - look.dp(6), fresh ? look.text : look.muted, look.mono);
                    write(canvas, parts[which], middle, at.top + tall * 0.65f, Math.min(tall * 0.08f, look.dp(13)), each, look.muted, look.regular);
                }
            } else {
                String value = heat == null ? NONE : number(heat.value) + (heat.unit.isEmpty() ? "" : heat.unit);
                write(canvas, value, x, at.top + tall * 0.43f, Math.min(tall * (heat == null ? 0.16f : 0.36f), look.dp(100)), room,
                        fresh && heat != null ? look.text : look.muted, look.mono);
                write(canvas, heat == null ? readings.isEmpty() ? "Waiting for data" : "Tyre temperature not sent" : "Tyre", x, at.top + tall * 0.65f, Math.min(tall * 0.08f, look.dp(13)), room, look.muted, look.regular);
            }
            List<String> more = new ArrayList<>();
            if (pressure != null) more.add("Pressure " + withUnit(pressure));
            if (brake != null) more.add("Brake " + withUnit(brake));
            if (wear != null) more.add("Wear " + withUnit(wear));
            write(canvas, more.isEmpty() ? readings.isEmpty() ? "" : "No pressure or brake readings" : String.join("   ", more), x, at.top + tall * 0.83f,
                    Math.min(tall * 0.11f, look.dp(19)), room, fresh && !more.isEmpty() ? look.text : look.muted, look.mono);
        }
    }

    private void timing(Canvas canvas, float top, float width, float height, float gap, boolean wide) {
        float split = top + (height - top) * 0.45f;
        tile(canvas, 0, top, width, split, "Current", time(find("current lap time", "stage time")), "Lap or stage time");
        Units.Reading delta = find("delta to best", "session delta time", "delta time");
        Units.Reading lap = find("laps completed", "lap number", "session current lap", "current lap");
        Units.Reading total = find("total laps", "session total laps", "laps in event");
        String lapNote = total != null && total.value > 0 ? "of " + Math.round(total.value)
                : readings.containsKey("laps completed") ? "Completed" : "";
        grid(canvas, new String[][]{
                {"Last", time(find("last lap time", "last stage time")), ""},
                {"Best", time(find("best lap time")), ""},
                {"Delta", delta == null ? NONE : String.format(Locale.getDefault(), "%+.3f", delta.value), delta == null ? missing() : "seconds"},
                {"Position", of(find("race position")), notRacing ? "Not in a race" : ""},
                {"Lap", notRacing ? NONE : of(lap), notRacing ? "Not in a race" : lapNote},
                {"Speed", speed(), units.speed()},
        }, wide ? 3 : 2, 0, split + gap, width, height, gap);
    }

    private void engine(Canvas canvas, float top, float width, float height, float gap, boolean wide) {
        Units.Reading power = find("engine power", "engine power ice"), torque = find("engine torque");
        Units.Reading boost = find("turbo boost", "boost", "turbo boost pressure", "turbo pressure", "turbo boost graphics");
        Units.Reading water = find("water temperature", "coolant temperature", "engine water temperature", "csp coolant temperature");
        Units.Reading oil = find("oil temperature", "engine oil temperature", "csp oil temperature");
        Units.Reading fuel = find("fuel", "fuel level", "fuel in tank");
        grid(canvas, new String[][]{
                {"RPM", rpm(), frame != null && Double.isFinite(frame.maxRpm) && frame.maxRpm > 0 ? "of " + Math.round(frame.maxRpm) : ""},
                {"Gear", gear(), ""},
                {"Speed", speed(), units.speed()},
                {"Power", of(power), unitOf(power)},
                {"Torque", of(torque), unitOf(torque)},
                {"Boost", of(boost), unitOf(boost)},
                {"Water", of(water), unitOf(water)},
                {"Oil", of(oil), unitOf(oil)},
                {"Fuel", of(fuel), unitOf(fuel)},
        }, 3, 0, top, width, height, gap);
    }

    private void truck(Canvas canvas, float top, float width, float height, float gap, boolean wide) {
        Units.Reading limit = find("speed limit"), range = find("fuel range"), worst = null;
        for (String part : new String[]{"engine wear", "transmission wear", "cabin wear", "chassis wear", "wheel wear"}) {
            Units.Reading wear = readings.get(part);
            if (wear != null && (worst == null || wear.value > worst.value)) worst = wear;
        }
        boolean limited = limit != null && limit.value >= 1;
        boolean over = limited && frame != null && Double.isFinite(frame.speedKmh)
                && Math.abs(frame.speedKmh) / (units.distance.equals("mi") ? 1.609344 : 1) > limit.value + 1;
        Units.Reading air = find("air pressure"), oil = find("oil pressure"), water = find("coolant temperature"), blue = find("adblue");
        grid(canvas, new String[][]{
                {over ? "Over the Limit" : "Speed", speed(), limited ? "Limit " + Math.round(limit.value) + " " + units.speed() : units.speed()},
                {"Gear", gear(), ""},
                {"RPM", rpm(), ""},
                {"Fuel", of(find("fuel")), range == null ? unitOf(find("fuel")) : "Range " + withUnit(range)},
                {"Air Pressure", of(air), unitOf(air)},
                {"AdBlue", of(blue), unitOf(blue)},
                {"Coolant", of(water), unitOf(water)},
                {"Oil Pressure", of(oil), unitOf(oil)},
                {"Worst Wear", of(worst), unitOf(worst)},
        }, wide ? 3 : 2, 0, top, width, height, gap);
    }

    private void map(Canvas canvas, float top, float width, float height, float gap, boolean wide) {
        float right = wide ? width * 0.74f : width, bottom = wide ? height : top + (height - top) * 0.7f;
        track(canvas, 0, top, right, bottom);
        String[][] beside = {{"Speed", speed(), units.speed()}, {"Gear", gear(), ""}};
        if (wide) grid(canvas, beside, 1, right + gap, top, width, height, gap);
        else grid(canvas, beside, 2, 0, bottom + gap, width, height, gap);
    }

    private void track(Canvas canvas, float left, float top, float right, float bottom) {
        panel(canvas, left, top, right, bottom);
        float wide = right - left;
        if (trail.size() < 2) {
            write(canvas, readings.containsKey("position x") || readings.containsKey("car 1 position x") || readings.containsKey("truck position x")
                            ? "Drive, and the road draws itself here." : readings.isEmpty() ? "Waiting for data" : "This game has not sent a position.",
                    left + wide / 2, (top + bottom) / 2, look.dp(20), wide - look.dp(30), look.muted, look.semi);
        } else {
            float minX = Float.MAX_VALUE, maxX = -Float.MAX_VALUE, minZ = Float.MAX_VALUE, maxZ = -Float.MAX_VALUE;
            for (float[] point : trail) {
                minX = Math.min(minX, point[0]);
                maxX = Math.max(maxX, point[0]);
                minZ = Math.min(minZ, point[1]);
                maxZ = Math.max(maxZ, point[1]);
            }
            float pad = look.dp(24);
            float scale = Math.min((wide - 2 * pad) / Math.max(50, maxX - minX), (bottom - top - 2 * pad) / Math.max(50, maxZ - minZ));
            float offsetX = left + wide / 2 - (minX + maxX) / 2 * scale, offsetY = (top + bottom) / 2 + (minZ + maxZ) / 2 * scale;
            path.reset();
            float[] before = null;
            float x = 0, y = 0;
            for (float[] point : trail) {
                x = offsetX + point[0] * scale;
                y = offsetY - point[1] * scale;
                // A jump is a restart or a reset to the road, not somewhere driven.
                if (before == null || Math.hypot(point[0] - before[0], point[1] - before[1]) > 150) path.moveTo(x, y);
                else path.lineTo(x, y);
                before = point;
            }
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(look.dp(5));
            paint.setStrokeJoin(Paint.Join.ROUND);
            paint.setStrokeCap(Paint.Cap.ROUND);
            paint.setColor(look.muted);
            canvas.drawPath(path, paint);
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(look.accent);
            canvas.drawCircle(x, y, look.dp(9), paint);
        }
    }

    // ----- Fuel strategy and forces -----

    private Units.Reading perLap() {
        return frame == null || !Double.isFinite(frame.fuelPerLap) ? null : units.show("Fuel per lap", frame.fuelPerLap, frame.fuelUnit);
    }

    private String lapsLeft() {
        return frame == null || !Double.isFinite(frame.lapsLeft) ? NONE : String.format(Locale.getDefault(), "%.1f", frame.lapsLeft);
    }

    /** Why there is no fuel figure yet. */
    private String needsLaps() {
        return readings.isEmpty() ? "Waiting for data" : find("fuel", "fuel level", "fuel in tank") == null ? "Fuel not sent by this game"
                : "Drive a full lap first";
    }

    private Units.Reading lapNumber() { return find("laps completed", "lap number", "session current lap", "current lap"); }

    private void strategy(Canvas canvas, float top, float width, float height, float gap, boolean wide) {
        float split = wide ? width * 0.4f : width, under = wide ? height : top + (height - top) * 0.45f;
        meter(canvas, 0, top, split, under);
        Units.Reading fuel = find("fuel", "fuel level", "fuel in tank"), used = perLap();
        grid(canvas, new String[][]{
                {"Fuel", of(fuel), unitOf(fuel)},
                {"Fuel Per Lap", of(used), used == null ? needsLaps() : used.unit},
                {"Laps of Fuel", lapsLeft(), used == null ? needsLaps() : "laps"},
                {"Position", of(find("race position")), notRacing ? "Not in a race" : ""},
                {"Lap", notRacing ? NONE : of(lapNumber()), notRacing ? "Not in a race" : ""},
                {"Last", time(find("last lap time", "last stage time")), ""},
        }, 2, wide ? split + gap : 0, wide ? top : under + gap, width, height, gap);
    }

    /** A dot for the force on the car now, with where it has just been behind it. */
    private void meter(Canvas canvas, float left, float top, float right, float bottom) {
        panel(canvas, left, top, right, bottom);
        float x = (left + right) / 2, tall = bottom - top, y = top + tall * 0.52f;
        float radius = Math.max(1, Math.min(right - left, tall * 0.68f) / 2 - look.dp(8));
        write(canvas, "G-FORCE", x, top + tall * 0.09f, Math.min(tall * 0.08f, look.dp(16)), right - left, look.muted, look.semi);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(look.dp(1.2f));
        paint.setColor(look.stroke);
        // Rings at 1 and 2 g.
        canvas.drawCircle(x, y, radius, paint);
        canvas.drawCircle(x, y, radius / 2, paint);
        canvas.drawLine(x - radius, y, x + radius, y, paint);
        canvas.drawLine(x, y - radius, x, y + radius, paint);
        paint.setStyle(Paint.Style.FILL);
        for (int i = 0; i < forces.size(); i++) {
            float side = Math.max(-2, Math.min(2, forces.get(i)[0])), ahead = Math.max(-2, Math.min(2, forces.get(i)[1]));
            boolean newest = i == forces.size() - 1;
            paint.setColor(newest ? look.accent : look.muted);
            paint.setAlpha(newest ? 255 : 30 + 140 * i / forces.size());
            canvas.drawCircle(x + side / 2 * radius, y - ahead / 2 * radius, look.dp(newest ? 9 : 4), paint);
        }
        paint.setAlpha(255);
        String now = frame == null || !Double.isFinite(frame.gSide) ? readings.isEmpty() ? "Waiting for data" : "Not sent by this game"
                : String.format(Locale.getDefault(), "%.2f g   most %.2f g", Math.hypot(frame.gSide, frame.gForward), hardest);
        write(canvas, now, x, top + tall * 0.93f, Math.min(tall * 0.07f, look.dp(17)), right - left - look.dp(10), look.text, look.mono);
    }

    // ----- Dashboards drawn on the PC -----

    private void drawDesigned(Canvas canvas, float width, float height, float gap, boolean flash) {
        if (designed.length() == 0) {
            write(canvas, "Add tiles to this dashboard on your PC, under Settings, Dashboards.", width / 2, height / 2,
                    look.dp(18), width - look.dp(30), look.muted, look.semi);
            return;
        }
        float column = width / 12f, row = height / 8f, half = gap / 2;
        for (int i = 0; i < designed.length(); i++) {
            JSONObject tile = designed.optJSONObject(i);
            if (tile == null) continue;
            float left = tile.optInt("x") * column, top = tile.optInt("y") * row;
            float right = left + tile.optInt("w") * column, bottom = top + tile.optInt("h") * row;
            // A gap between neighbours, none against the edge.
            draw(canvas, tile.optString("kind"), left > 1 ? left + half : left, top > 1 ? top + half : top,
                    right < width - 1 ? right - half : right, bottom < height - 1 ? bottom - half : bottom, flash);
        }
    }

    private void reading(Canvas canvas, float left, float top, float right, float bottom, String label, Units.Reading value) {
        tile(canvas, left, top, right, bottom, label, of(value), unitOf(value));
    }

    private void draw(Canvas canvas, String kind, float left, float top, float right, float bottom, boolean flash) {
        switch (kind) {
            case "speed": tile(canvas, left, top, right, bottom, "Speed", speed(), units.speed()); break;
            case "gear": tile(canvas, left, top, right, bottom, "Gear", gear(), ""); break;
            case "rpm": tile(canvas, left, top, right, bottom, "RPM", rpm(), ""); break;
            case "revs": revBar(canvas, left, top, right - left, bottom - top, flash); break;
            case "pedals": pedals(canvas, left, top, right, bottom); break;
            case "gforce": meter(canvas, left, top, right, bottom); break;
            case "flag": {
                String flag = frame == null ? "" : frame.flag;
                tile(canvas, left, top, right, bottom, "Flag", flag.isEmpty() ? NONE : flag, flag.isEmpty() ? "No flag" : "");
                break;
            }
            case "fuel": reading(canvas, left, top, right, bottom, "Fuel", find("fuel", "fuel level", "fuel in tank")); break;
            case "fuel_per_lap": {
                Units.Reading used = perLap();
                tile(canvas, left, top, right, bottom, "Fuel Per Lap", of(used), used == null ? needsLaps() : used.unit);
                break;
            }
            case "laps_left": tile(canvas, left, top, right, bottom, "Laps of Fuel", lapsLeft(), perLap() == null ? needsLaps() : "laps"); break;
            case "current_lap": tile(canvas, left, top, right, bottom, "Current", time(find("current lap time", "stage time")), ""); break;
            case "last_lap": tile(canvas, left, top, right, bottom, "Last", time(find("last lap time", "last stage time")), ""); break;
            case "best_lap": tile(canvas, left, top, right, bottom, "Best", time(find("best lap time")), ""); break;
            case "delta": {
                Units.Reading delta = find("delta to best", "session delta time", "delta time");
                tile(canvas, left, top, right, bottom, "Delta", delta == null ? NONE : String.format(Locale.getDefault(), "%+.3f", delta.value),
                        delta == null ? missing() : "seconds");
                break;
            }
            case "position": tile(canvas, left, top, right, bottom, "Position", of(find("race position")), notRacing ? "Not in a race" : ""); break;
            case "lap": tile(canvas, left, top, right, bottom, "Lap", notRacing ? NONE : of(lapNumber()), notRacing ? "Not in a race" : ""); break;
            case "water": reading(canvas, left, top, right, bottom, "Water", find("water temperature", "coolant temperature", "engine water temperature", "csp coolant temperature")); break;
            case "oil": reading(canvas, left, top, right, bottom, "Oil", find("oil temperature", "engine oil temperature", "csp oil temperature")); break;
            case "boost": reading(canvas, left, top, right, bottom, "Boost", find("turbo boost", "boost", "turbo boost pressure", "turbo pressure", "turbo boost graphics")); break;
            case "tyre_fl": tyre(canvas, left, top, right, bottom, 0); break;
            case "tyre_fr": tyre(canvas, left, top, right, bottom, 1); break;
            case "tyre_rl": tyre(canvas, left, top, right, bottom, 2); break;
            case "tyre_rr": tyre(canvas, left, top, right, bottom, 3); break;
            case "map": track(canvas, left, top, right, bottom); break;
            default: tile(canvas, left, top, right, bottom, kind, NONE, "Update this app");
        }
    }

    private void tyre(Canvas canvas, float left, float top, float right, float bottom, int which) {
        String corner = CORNERS[which];
        Units.Reading heat = corner(corner, " tyre core temperature", " tyre temperature", " tyre middle temperature",
                " tyre centre temperature", " tyre surface temperature", " tyre carcass temperature");
        Units.Reading pressure = corner(corner, " tyre pressure", " tyre pressure graphics");
        tile(canvas, left, top, right, bottom, corner, heat == null ? NONE : number(heat.value) + heat.unit,
                pressure != null ? withUnit(pressure) : heat == null ? missing() : "");
    }

    /** Inner, middle and outer temperatures, only when the game sends all three. */
    private Units.Reading[] across(String corner) {
        Units.Reading inner = readings.get(corner + " tyre inner temperature"), middle = readings.get(corner + " tyre middle temperature"),
                outer = readings.get(corner + " tyre outer temperature");
        return inner == null || middle == null || outer == null ? null : new Units.Reading[]{inner, middle, outer};
    }

    private void pedals(Canvas canvas, float left, float top, float right, float bottom) {
        panel(canvas, left, top, right, bottom);
        Double[] values = frame == null ? new Double[3] : new Double[]{frame.throttle, frame.brake, frame.clutch};
        String[] names = {"THR", "BRK", "CLU"};
        int[] colours = {look.live, look.danger, look.warning};
        float each = (bottom - top - look.dp(12)) / 3;
        for (int i = 0; i < 3; i++) {
            float middle = top + look.dp(6) + each * (i + 0.5f), from = left + look.dp(52), to = right - look.dp(12);
            float thick = Math.min(each * 0.55f, look.dp(22));
            write(canvas, names[i], left + look.dp(28), middle, Math.min(each * 0.45f, look.dp(14)), look.dp(36), look.muted, look.semi);
            box.set(from, middle - thick / 2, to, middle + thick / 2);
            paint.setColor(look.raised);
            canvas.drawRoundRect(box, thick / 2, thick / 2, paint);
            if (values[i] == null || !fresh) continue;
            box.right = from + (to - from) * (float) Math.max(0, Math.min(1, values[i]));
            paint.setColor(colours[i]);
            canvas.drawRoundRect(box, thick / 2, thick / 2, paint);
        }
    }

    private void custom(Canvas canvas, float top, float width, float height, float gap, boolean wide) {
        int columns = wide ? 3 : 2;
        for (int i = 0; i < CUSTOM_TILES; i++) {
            String name = preferences.getString("custom_" + i, CUSTOM_START[i]);
            String value, note, label = name;
            if (name.equals("Speed")) { value = speed(); note = units.speed(); }
            else if (name.equals("Gear")) { value = gear(); note = ""; }
            else if (name.equals("RPM")) { value = rpm(); note = ""; }
            else {
                Units.Reading reading = readings.get(name);
                if (name.endsWith("lap time") || name.endsWith("stage time")) { value = time(reading); note = ""; }
                else { value = of(reading); note = unitOf(reading); }
                if (reading != null) label = reading.name;
            }
            RectF at = cell(customBoxes[i], i, columns, CUSTOM_TILES / columns, 0, top, width, height, gap);
            tile(canvas, at.left, at.top, at.right, at.bottom, label, value, note);
        }
    }

    // ----- Choosing what the custom tiles hold -----

    /** A tap on a custom tile changes what it shows. Swipes are left to whoever is listening. */
    @Override public boolean onTouchEvent(MotionEvent event) {
        if (!layout.equals("Custom")) return super.onTouchEvent(event);
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            downX = event.getX();
            downY = event.getY();
            return true;
        }
        if (event.getActionMasked() == MotionEvent.ACTION_UP && Math.hypot(event.getX() - downX, event.getY() - downY) < look.dp(16)) {
            // Mirrored for a windscreen, touches already arrive in the drawing's own places.
            for (int i = 0; i < CUSTOM_TILES; i++) if (customBoxes[i].contains(downX, downY)) choose(i);
        }
        return true;
    }

    private void choose(int tile) {
        List<String> keys = new ArrayList<>(), labels = new ArrayList<>();
        for (String name : BUILT_IN) {
            keys.add(name);
            labels.add(name);
        }
        for (Map.Entry<String, Units.Reading> one : readings.entrySet()) {
            keys.add(one.getKey());
            labels.add(one.getValue().name);
        }
        new AlertDialog.Builder(getContext(), android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle(readings.isEmpty() ? "Start driving to see everything your game sends" : "Show in This Tile")
                .setItems(labels.toArray(new String[0]), (dialog, which) -> {
                    preferences.edit().putString("custom_" + tile, keys.get(which)).apply();
                    invalidate();
                })
                .show();
    }
}
