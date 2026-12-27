package com.kimdog_studios.kimdog_controller;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.os.SystemClock;
import android.view.View;

/** The driving screen, drawn to fit whatever space it has: revs, gear, speed and pedals. */
final class DashView extends View {
    private static final int LIGHTS = 18;
    private final Look look;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF box = new RectF();
    private final Paint.FontMetrics metrics = new Paint.FontMetrics();
    private final String[] names = {"Throttle", "Brake", "Clutch"};
    private final Double[] values = new Double[3];
    private final int[] colours;
    private TelemetryFrame frame;
    private boolean fresh;
    private String speedUnit = "mph";

    /** How far up the revs the screen flashes, from 0 to 1. */
    private final double shiftAt;

    DashView(Context context, Look look, double shiftAt) {
        super(context);
        this.look = look;
        this.shiftAt = shiftAt;
        colours = new int[]{look.live, look.danger, look.accent};
        setContentDescription("Driving dashboard");
    }

    /** fresh is false once the PC has stopped sending, so old numbers are dimmed. */
    void show(TelemetryFrame next, boolean isFresh, String unit) {
        boolean same = isFresh == fresh && unit.equals(speedUnit) && looksLike(frame, next);
        frame = next;
        if (same) return;
        fresh = isFresh;
        speedUnit = unit;
        invalidate();
    }

    private static boolean looksLike(TelemetryFrame a, TelemetryFrame b) {
        if (a == b) return true;
        if (a == null || b == null) return false;
        return a.gear == b.gear && Double.compare(a.rpm, b.rpm) == 0 && Double.compare(a.maxRpm, b.maxRpm) == 0
                && Math.round(a.speedKmh * 4) == Math.round(b.speedKmh * 4) && java.util.Objects.equals(a.throttle, b.throttle)
                && java.util.Objects.equals(a.brake, b.brake) && java.util.Objects.equals(a.clutch, b.clutch);
    }

    private double revs() {
        if (frame == null || !Double.isFinite(frame.rpm) || !Double.isFinite(frame.maxRpm) || frame.maxRpm <= 0) return 0;
        return Math.max(0, Math.min(1, frame.rpm / frame.maxRpm));
    }

    @Override protected void onDraw(Canvas canvas) {
        float width = getWidth(), height = getHeight(), gap = look.dp(10);
        boolean wide = width > height * 1.15f;
        boolean redline = fresh && revs() >= shiftAt;
        boolean flash = redline && (SystemClock.uptimeMillis() / 110) % 2 == 0;

        float barHeight = Math.min(height * 0.085f, look.dp(54));
        revBar(canvas, 0, 0, width, barHeight, flash);
        float pedalsHeight = Math.min(height * 0.24f, look.dp(150));
        float top = barHeight + gap, bottom = height - pedalsHeight - gap;

        if (wide) {
            float side = (width - 2 * gap) * 0.3f;
            tile(canvas, 0, top, side, bottom, "SPEED", speedText(), speedUnit);
            gear(canvas, side + gap, top, width - side - gap, bottom, flash);
            tile(canvas, width - side, top, width, bottom, "RPM", number(frame == null ? Double.NaN : frame.rpm), maxText());
        } else {
            float split = top + (bottom - top) * 0.6f;
            gear(canvas, 0, top, width, split, flash);
            float half = (width - gap) / 2;
            tile(canvas, 0, split + gap, half, bottom, "SPEED", speedText(), speedUnit);
            tile(canvas, half + gap, split + gap, width, bottom, "RPM", number(frame == null ? Double.NaN : frame.rpm), maxText());
        }
        pedals(canvas, 0, bottom + gap, width, height);
        if (redline) postInvalidateDelayed(110);
    }

    private void revBar(Canvas canvas, float left, float top, float right, float bottom, boolean flash) {
        float gap = look.dp(3), each = (right - left - gap * (LIGHTS - 1)) / LIGHTS;
        int lit = fresh ? (int) Math.round(revs() * LIGHTS) : 0;
        for (int i = 0; i < LIGHTS; i++) {
            int colour = i >= LIGHTS * 0.83f ? look.danger : i >= LIGHTS * 0.62f ? look.warning : look.live;
            paint.setColor(flash ? look.danger : i < lit ? colour : look.raised);
            box.set(left + i * (each + gap), top, left + i * (each + gap) + each, bottom);
            canvas.drawRoundRect(box, look.dp(4), look.dp(4), paint);
        }
    }

    private void panel(Canvas canvas, float left, float top, float right, float bottom, int fill, int border) {
        box.set(left, top, right, bottom);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(fill);
        canvas.drawRoundRect(box, look.dp(16), look.dp(16), paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(look.dp(1.2f));
        paint.setColor(border);
        canvas.drawRoundRect(box, look.dp(16), look.dp(16), paint);
        paint.setStyle(Paint.Style.FILL);
    }

    /** Writes centred on a point, shrinking to stay inside the width. */
    private void write(Canvas canvas, String value, float x, float middle, float size, float room, int colour, Typeface face) {
        if (size > look.dp(24) && value.equals("—")) { size *= 0.3f; colour = look.muted; }
        paint.setTypeface(face);
        paint.setTextSize(size);
        float measured = paint.measureText(value);
        if (measured > room) paint.setTextSize(size * room / measured);
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setColor(colour);
        paint.getFontMetrics(metrics);
        canvas.drawText(value, x, middle - (metrics.ascent + metrics.descent) / 2, paint);
    }

    private void gear(Canvas canvas, float left, float top, float right, float bottom, boolean flash) {
        panel(canvas, left, top, right, bottom, flash ? 0x33ff4d5e : look.surface, flash ? look.danger : look.accent);
        float x = (left + right) / 2, tall = bottom - top;
        write(canvas, "GEAR", x, top + tall * 0.11f, Math.min(tall * 0.07f, look.dp(18)), right - left, look.muted, look.semi);
        String value = frame == null || frame.gear == Integer.MIN_VALUE ? "—" : frame.gear < 0 ? "R" : frame.gear == 0 ? "N" : String.valueOf(frame.gear);
        write(canvas, value, x, top + tall * 0.56f, Math.min(tall * 0.78f, (right - left) * 1.1f), (right - left) * 0.8f, fresh ? look.text : look.muted, look.mono);
    }

    private void tile(Canvas canvas, float left, float top, float right, float bottom, String label, String value, String note) {
        panel(canvas, left, top, right, bottom, look.surface, look.stroke);
        float x = (left + right) / 2, tall = bottom - top, room = right - left - look.dp(16);
        write(canvas, label, x, top + tall * 0.16f, Math.min(tall * 0.11f, look.dp(17)), room, look.muted, look.semi);
        write(canvas, value, x, top + tall * 0.52f, Math.min(tall * 0.46f, look.dp(120)), room, fresh ? look.text : look.muted, look.mono);
        write(canvas, note, x, top + tall * 0.84f, Math.min(tall * 0.11f, look.dp(17)), room, look.muted, look.regular);
    }

    private void pedals(Canvas canvas, float left, float top, float right, float bottom) {
        panel(canvas, left, top, right, bottom, look.surface, look.stroke);
        values[0] = frame == null ? null : frame.throttle;
        values[1] = frame == null ? null : frame.brake;
        values[2] = frame == null ? null : frame.clutch;
        float pad = look.dp(14), row = (bottom - top - pad) / 3;
        float size = Math.min(row * 0.45f, look.dp(15)), nameRoom = look.dp(64), valueRoom = look.dp(46);
        for (int i = 0; i < 3; i++) {
            float middle = top + pad / 2 + row * i + row / 2;
            write(canvas, names[i], left + pad + nameRoom / 2, middle, size, nameRoom, look.muted, look.semi);
            float from = left + pad + nameRoom + look.dp(6), to = right - pad - valueRoom - look.dp(6);
            float thick = Math.min(row * 0.42f, look.dp(14));
            box.set(from, middle - thick / 2, to, middle + thick / 2);
            paint.setColor(look.raised);
            canvas.drawRoundRect(box, thick / 2, thick / 2, paint);
            if (values[i] != null && fresh) {
                box.right = from + (to - from) * (float) Math.max(0, Math.min(1, values[i]));
                paint.setColor(colours[i]);
                canvas.drawRoundRect(box, thick / 2, thick / 2, paint);
            }
            String percent = values[i] == null ? "—" : Math.round(values[i] * 100) + "%";
            write(canvas, percent, right - pad - valueRoom / 2, middle, size, valueRoom, look.text, look.mono);
        }
    }

    private String speedText() {
        if (frame == null || !Double.isFinite(frame.speedKmh)) return "—";
        double speed = speedUnit.equals("mph") ? frame.speedKmh * 0.6213711922 : frame.speedKmh;
        return String.valueOf(Math.round(Math.abs(speed)));
    }

    private String maxText() {
        return frame == null || !Double.isFinite(frame.maxRpm) || frame.maxRpm <= 0 ? "" : "of " + Math.round(frame.maxRpm);
    }

    private static String number(double value) {
        return Double.isFinite(value) ? String.valueOf(Math.round(value)) : "—";
    }
}
