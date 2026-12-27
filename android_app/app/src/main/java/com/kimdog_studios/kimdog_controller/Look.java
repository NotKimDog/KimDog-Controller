package com.kimdog_studios.kimdog_controller;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.widget.TextView;

import androidx.core.content.res.ResourcesCompat;

/** The desktop app's colours and fonts, so both look like one product. */
final class Look {
    final boolean light;
    final int canvas, navigation, surface, raised, stroke, text, muted, accent, accentDeep, accentSoft, live, warning, danger;
    final Typeface regular, semi, heavy, mono;
    private final float density, scaled;

    /** theme is "dark", "light" or "system". */
    Look(Context context, String theme) {
        density = context.getResources().getDisplayMetrics().density;
        scaled = context.getResources().getDisplayMetrics().scaledDensity;
        boolean systemLight = (context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_NO;
        light = theme.equals("light") || (theme.equals("system") && systemLight);
        canvas = light ? 0xfff2f3f7 : 0xff07080b;
        navigation = light ? 0xffffffff : 0xff0a0b10;
        surface = light ? 0xffffffff : 0xff11131a;
        raised = light ? 0xffeceef5 : 0xff1a1d27;
        stroke = light ? 0x1c141828 : 0x17ffffff;
        text = light ? 0xff000000 : 0xffffffff;
        muted = light ? 0xff3d4358 : 0xff929bb0;
        accent = 0xff9d6bff;
        accentDeep = 0xff6d28d9;
        accentSoft = 0x2b8b5cf6;
        live = light ? 0xff0b7d4f : 0xff34e29b;
        warning = light ? 0xff8f5600 : 0xffffc04d;
        danger = light ? 0xffc81e36 : 0xffff4d5e;
        regular = ResourcesCompat.getFont(context, R.font.geist_400);
        semi = ResourcesCompat.getFont(context, R.font.geist_600);
        heavy = ResourcesCompat.getFont(context, R.font.geist_800);
        mono = ResourcesCompat.getFont(context, R.font.geist_mono_700);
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
        shape.setCornerRadius(dp(radius));
        shape.setStroke(dp(1), border);
        return shape;
    }

    /** A box that ripples when touched. */
    RippleDrawable pressable(int fill, int border, int radius) {
        return new RippleDrawable(ColorStateList.valueOf(accentSoft), box(fill, border, radius), box(0xffffffff, 0, radius));
    }
}
