package com.kimdog_studios.kimdog_controller;

import android.annotation.SuppressLint;
import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.drawable.Drawable;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.widget.EditText;
import android.widget.GridLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Twelve buttons that press buttons on the PC, for a game to be bound to. */
@SuppressLint("ViewConstructor")
final class ButtonBox extends LinearLayout {
    interface Press { void press(int button); }

    private static final int[] ICONS = {0, R.drawable.key_lights, R.drawable.key_flash, R.drawable.key_wipers,
            R.drawable.key_horn, R.drawable.key_left, R.drawable.key_right, R.drawable.key_up, R.drawable.key_down,
            R.drawable.key_camera, R.drawable.key_engine, R.drawable.key_pit, R.drawable.key_brake};
    private static final String[] ICON_NAMES = {"None", "Lights", "Flash", "Wipers", "Horn", "Left", "Right", "Up",
            "Down", "Camera", "Engine", "Pit", "Handbrake"};

    private final Look look;
    private final SharedPreferences preferences;
    private boolean editing;

    @SuppressLint("ClickableViewAccessibility")
    ButtonBox(Context context, Look look, SharedPreferences preferences, Press press) {
        super(context);
        this.look = look;
        this.preferences = preferences;
        setOrientation(VERTICAL);
        boolean wide = context.getResources().getConfiguration().screenWidthDp > context.getResources().getConfiguration().screenHeightDp;
        int columns = wide ? 4 : 3, rows = 12 / columns;
        for (int row = 0; row < rows; row++) {
            LinearLayout line = new LinearLayout(context);
            for (int column = 0; column < columns; column++) {
                final int button = row * columns + column + 1;
                TextView key = look.text(context, "", 30, look.text, look.heavy);
                key.setGravity(Gravity.CENTER);
                key.setBackground(look.box(look.surface, look.stroke, 16));
                label(key, button);
                // Pressed as the finger lands, not when it lifts.
                key.setOnTouchListener((view, event) -> {
                    int action = event.getActionMasked();
                    if (action == MotionEvent.ACTION_DOWN) {
                        view.setBackground(look.box(look.accentSoft, look.accent, 16));
                        view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                        if (!editing) press.press(button);
                    } else if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
                        view.setBackground(look.box(look.surface, look.stroke, 16));
                        if (editing && action == MotionEvent.ACTION_UP) edit(key, button);
                    }
                    return true;
                });
                LayoutParams size = new LayoutParams(0, -1, 1);
                if (column > 0) size.leftMargin = look.dp(10);
                line.addView(key, size);
            }
            LayoutParams tall = new LayoutParams(-1, 0, 1);
            if (row > 0) tall.topMargin = look.dp(10);
            addView(line, tall);
        }
        LinearLayout foot = new LinearLayout(context);
        foot.setGravity(Gravity.CENTER_VERTICAL);
        String bind = "In your game's controls, choose an action, then tap a button here.";
        TextView help = look.text(context, bind, 12, look.muted, look.regular);
        foot.addView(help, new LayoutParams(0, -2, 1));
        TextView change = look.text(context, "Edit Buttons", 13, look.text, look.semi);
        change.setPadding(look.dp(14), look.dp(8), look.dp(14), look.dp(8));
        change.setBackground(look.box(look.surface, look.stroke, 10));
        change.setOnClickListener(view -> {
            editing = !editing;
            change.setText(editing ? "Done" : "Edit Buttons");
            help.setText(editing ? "Tap a button to give it a name and a picture. Nothing is pressed while editing." : bind);
        });
        foot.addView(change);
        LayoutParams under = new LayoutParams(-1, -2);
        under.topMargin = look.dp(8);
        addView(foot, under);
    }

    private void label(TextView key, int button) {
        String name = preferences.getString("button_name_" + button, "");
        int icon = preferences.getInt("button_icon_" + button, 0);
        boolean plain = name.isEmpty() && icon == 0;
        key.setText(plain ? String.valueOf(button) : name);
        key.setTextSize(plain ? 30 : 16);
        Drawable picture = icon > 0 && icon < ICONS.length ? getContext().getDrawable(ICONS[icon]).mutate() : null;
        if (picture != null) {
            picture.setTint(look.text);
            picture.setBounds(0, 0, look.dp(44), look.dp(44));
        }
        key.setCompoundDrawables(null, picture, null, null);
        // A picture above nothing sits in the middle of the button.
        key.setPadding(look.dp(4), picture != null ? look.dp(14) : 0, look.dp(4), 0);
        key.setContentDescription(name.isEmpty() ? "Button " + button : name + ", button " + button);
    }

    private void edit(TextView key, int button) {
        Context context = getContext();
        LinearLayout body = new LinearLayout(context);
        body.setOrientation(VERTICAL);
        body.setPadding(look.dp(20), look.dp(8), look.dp(20), 0);
        EditText name = new EditText(context);
        name.setSingleLine(true);
        name.setHint("Name, such as Wipers");
        name.setText(preferences.getString("button_name_" + button, ""));
        name.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(16)});
        body.addView(name);
        final int[] chosen = {preferences.getInt("button_icon_" + button, 0)};
        GridLayout icons = new GridLayout(context);
        icons.setColumnCount(5);
        ImageView[] all = new ImageView[ICONS.length];
        for (int i = 0; i < ICONS.length; i++) {
            final int which = i;
            ImageView one = new ImageView(context);
            if (ICONS[i] != 0) {
                one.setImageResource(ICONS[i]);
                one.setColorFilter(0xffffffff);
            }
            one.setContentDescription(ICON_NAMES[i]);
            one.setPadding(look.dp(10), look.dp(10), look.dp(10), look.dp(10));
            one.setBackgroundColor(i == chosen[0] ? look.accent : 0);
            one.setOnClickListener(view -> {
                all[chosen[0]].setBackgroundColor(0);
                chosen[0] = which;
                view.setBackgroundColor(look.accent);
            });
            all[i] = one;
            icons.addView(one, look.dp(52), look.dp(52));
        }
        body.addView(icons);
        new AlertDialog.Builder(context, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle("Button " + button)
                .setView(body)
                .setPositiveButton("Save", (dialog, which) -> {
                    preferences.edit().putString("button_name_" + button, name.getText().toString().trim())
                            .putInt("button_icon_" + button, chosen[0]).apply();
                    label(key, button);
                })
                .setNegativeButton("Cancel", null)
                .show();
    }
}
