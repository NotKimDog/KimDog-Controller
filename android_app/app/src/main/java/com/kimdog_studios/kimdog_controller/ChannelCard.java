package com.kimdog_studios.kimdog_controller;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.text.TextPaint;
import android.text.TextUtils;
import android.view.View;

/**
 * A desktop-style card of named values. It is drawn as one view, so a few hundred live channels cost
 * a redraw and never a new layout.
 */
final class ChannelCard extends View {
    private final Look look;
    private final TextPaint paint = new TextPaint(Paint.ANTI_ALIAS_FLAG);
    private final RectF box = new RectF();
    private final String title;
    private final String[] names, shortNames, values;
    private final int head, row, pad;
    private int fittedWidth = -1;

    ChannelCard(Context context, Look look, String title, String[] names) {
        super(context);
        this.look = look;
        this.title = title;
        this.names = names;
        shortNames = new String[names.length];
        values = new String[names.length];
        head = look.dp(46);
        row = look.dp(31);
        pad = look.dp(16);
    }

    int rows() { return names.length; }

    boolean set(int index, String value) {
        if (value.equals(values[index])) return false;
        values[index] = value;
        return true;
    }

    @Override protected void onMeasure(int width, int height) {
        setMeasuredDimension(MeasureSpec.getSize(width), head + row * names.length + look.dp(10));
    }

    @Override protected void onDraw(Canvas canvas) {
        int width = getWidth();
        box.set(0, 0, width, getHeight());
        paint.setColor(look.surface);
        canvas.drawRoundRect(box, look.dp(8), look.dp(8), paint);

        paint.setTypeface(look.heavy);
        paint.setTextSize(look.sp(15));
        paint.setColor(look.text);
        paint.setTextAlign(Paint.Align.LEFT);
        canvas.drawText(title, pad, look.dp(29), paint);
        paint.setColor(look.stroke);
        canvas.drawRect(pad, head - look.dp(5), width - pad, head - look.dp(4), paint);

        float size = look.sp(13);
        if (fittedWidth != width) {
            fittedWidth = width;
            paint.setTypeface(look.regular);
            paint.setTextSize(size);
            for (int i = 0; i < names.length; i++)
                shortNames[i] = TextUtils.ellipsize(names[i], paint, width * 0.6f - pad, TextUtils.TruncateAt.END).toString();
        }
        paint.setTextSize(size);
        for (int i = 0; i < names.length; i++) {
            float line = head + row * i + look.dp(19);
            paint.setTypeface(look.regular);
            paint.setColor(look.muted);
            paint.setTextAlign(Paint.Align.LEFT);
            canvas.drawText(shortNames[i], pad, line, paint);
            if (values[i] == null) continue;
            paint.setTypeface(look.mono);
            paint.setColor(look.text);
            paint.setTextAlign(Paint.Align.RIGHT);
            canvas.drawText(values[i], width - pad, line, paint);
        }
        paint.setTextAlign(Paint.Align.LEFT);
    }
}
