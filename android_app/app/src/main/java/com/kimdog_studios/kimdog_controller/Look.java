package com.kimdog_studios.kimdog_controller;

import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.widget.TextView;

import androidx.core.content.res.ResourcesCompat;

import org.json.JSONObject;

/** The desktop app's colours and fonts, so both look like one product. */
final class Look {
    final boolean light;
    /** The line round a card: only where the card is the same colour as what is behind it. */
    final int edge;
    final int canvas, navigation, surface, raised, stroke, text, muted, accent, accentDeep, accentSoft, live, warning, danger;
    final Typeface regular, semi, heavy, mono;
    private final float density, scaled, rounding;

    /** The desktop's default purple. */
    static final String PURPLE = "#9d6bff";

    /** The PC's look when this device is set to match it, and its own choices otherwise. */
    static Look from(Context context, SharedPreferences preferences) {
        if (preferences.getBoolean("match_pc", false)) {
            try {
                JSONObject pc = new JSONObject(preferences.getString("pc_look", ""));
                return new Look(context, pc.optString("theme", "dark"), pc.optString("accent", PURPLE),
                        pc.optString("font", "geist"), pc.optString("textWeight", "normal"), pc.optJSONObject("made"));
            } catch (Exception notHeardYet) { /* This device's own, until the PC answers. */ }
        }
        return new Look(context, preferences.getString("theme", "dark"), preferences.getString("accent", PURPLE),
                preferences.getString("font", "geist"), preferences.getString("weight", "normal"), null);
    }

    static int colour(String value, int otherwise) {
        try { return value.length() == 7 ? android.graphics.Color.parseColor(value) : otherwise; }
        catch (IllegalArgumentException unreadable) { return otherwise; }
    }

    private static int mix(int base, int other, float share) {
        int mixed = 0xff000000;
        for (int shift = 0; shift <= 16; shift += 8)
            mixed |= Math.round(((base >> shift) & 0xff) * (1 - share) + ((other >> shift) & 0xff) * share) << shift;
        return mixed;
    }

    /**
     * theme is "dark", "light", "oled" or "system"; font "geist", "mono" or "system"; weight
     * "normal", "bold" or "black". made is a theme built on the desktop, which sets every colour.
     */
    private Look(Context context, String theme, String chosen, String font, String weight, JSONObject made) {
        density = context.getResources().getDisplayMetrics().density;
        scaled = context.getResources().getDisplayMetrics().scaledDensity;
        boolean systemLight = (context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_NO;
        boolean oled = theme.equals("oled");
        if (made != null) {
            canvas = colour(made.optString("background"), 0xff07080b);
            light = android.graphics.Color.luminance(canvas) > 0.4f;
            navigation = colour(made.optString("sidebar"), 0xff0a0b10);
            surface = colour(made.optString("cards"), 0xff11131a);
            text = colour(made.optString("text"), 0xffffffff);
            muted = colour(made.optString("muted"), 0xff929bb0);
            raised = mix(surface, text, 0.06f);
            stroke = (text & 0x00ffffff) | 0x21000000;
            chosen = made.optString("accent", chosen);
        } else {
            light = theme.equals("light") || (theme.equals("system") && systemLight);
            canvas = light ? 0xfff2f3f7 : oled ? 0xff000000 : 0xff07080b;
            navigation = light ? 0xffffffff : oled ? 0xff000000 : 0xff0a0b10;
            surface = light ? 0xffffffff : oled ? 0xff000000 : 0xff11131a;
            raised = light ? 0xffeceef5 : oled ? 0xff0b0b0e : 0xff1a1d27;
            stroke = light ? 0x1c141828 : oled ? 0x24ffffff : 0x17ffffff;
            text = light ? 0xff000000 : 0xffffffff;
            muted = light ? 0xff3d4358 : 0xff929bb0;
        }
        edge = surface == canvas ? stroke : 0;
        accent = colour(chosen, 0xff9d6bff);
        accentDeep = accent == 0xff9d6bff ? 0xff6d28d9 : mix(accent, 0xff000000, 0.32f);
        accentSoft = (accent & 0x00ffffff) | 0x2b000000;
        rounding = made == null ? 1f : made.optInt("radius", 18) / 18f;
        live = light ? 0xff0b7d4f : 0xff34e29b;
        warning = light ? 0xff8f5600 : 0xffffc04d;
        danger = light ? 0xffc81e36 : 0xffff4d5e;
        int heaviness = weight.equals("black") ? 2 : weight.equals("bold") ? 1 : 0;
        Typeface[] faces = faces(context, font);
        regular = faces[heaviness == 0 ? 0 : heaviness == 1 ? 1 : 2];
        semi = faces[heaviness == 0 ? 1 : 2];
        heavy = faces[2];
        mono = font.equals("system") ? Typeface.create("sans-serif-medium", Typeface.BOLD)
                : ResourcesCompat.getFont(context, heaviness == 2 ? R.font.geist_mono_800 : R.font.geist_mono_700);
    }

    /** Normal, medium and heavy, in one of the desktop's three fonts. */
    static Typeface[] faces(Context context, String font) {
        if (font.equals("system")) return new Typeface[]{Typeface.create("sans-serif", Typeface.NORMAL),
                Typeface.create("sans-serif-medium", Typeface.NORMAL), Typeface.create("sans-serif-black", Typeface.NORMAL)};
        boolean fixed = font.equals("mono");
        return new Typeface[]{ResourcesCompat.getFont(context, fixed ? R.font.geist_mono_400 : R.font.geist_400),
                ResourcesCompat.getFont(context, fixed ? R.font.geist_mono_700 : R.font.geist_600),
                ResourcesCompat.getFont(context, fixed ? R.font.geist_mono_800 : R.font.geist_800)};
    }

    int dp(float value) { return Math.round(value * density); }

    /** Text size in pixels for drawing by hand, following the device's font size. */
    float sp(float value) { return value * scaled; }

    TextView text(Context context, String value, int size, int color, Typeface face) {
        TextView view = new TextView(context);
        view.setText(value);
        view.setTextSize(size);
        view.setTextColor(color);
        view.setTypeface(face);
        return view;
    }

    GradientDrawable box(int fill, int border, int radius) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(fill);
        shape.setCornerRadius(dp(radius * rounding));
        shape.setStroke(dp(1), border);
        return shape;
    }

    /** A box that ripples when touched. */
    RippleDrawable pressable(int fill, int border, int radius) {
        return new RippleDrawable(ColorStateList.valueOf(accentSoft), box(fill, border, radius), box(0xffffffff, 0, radius));
    }
}
