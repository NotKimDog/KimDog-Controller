package com.kimdog_studios.kimdog_controller;

import android.app.Activity;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.os.Handler;
import android.os.Looper;
import android.text.InputFilter;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONObject;

import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/** The first start: reach the PC, pair with it and choose how this device looks. */
final class SetupWizard {
    interface Host {
        Look look();
        void present(View view);
        /** Takes the look again after a choice here changes it. */
        void restyle();
        void finished(String url, String mode);
    }

    private static final String WIRED_URL = MainActivity.WIRED_URL;
    private static final String[] STEPS = {"Welcome", "Connect", "Pair", "Make It Yours"};

    private final Activity activity;
    private final SharedPreferences preferences;
    private final Host host;
    private final Handler main = new Handler(Looper.getMainLooper());
    private Look look;
    private int step;
    /** Set once the PC has answered. */
    private String url = "", mode = "", pcName = "";
    private String status = "";
    private boolean busy;
    private String typed = "";
    /** A code read from the PC's QR code, waiting for the PC to answer. */
    private String scanned = "";

    SetupWizard(Activity activity, SharedPreferences preferences, Host host) {
        this.activity = activity;
        this.preferences = preferences;
        this.host = host;
    }

    boolean back() {
        if (step == 0) return false;
        step--;
        status = "";
        show();
        return true;
    }

    void show() {
        look = host.look();
        LinearLayout column = new LinearLayout(activity);
        column.setOrientation(LinearLayout.VERTICAL);
        LinearLayout dots = new LinearLayout(activity);
        dots.setGravity(Gravity.CENTER);
        for (int i = 0; i < STEPS.length; i++) {
            View dot = new View(activity);
            dot.setBackground(look.box(i <= step ? look.accent : look.raised, 0, 3));
            LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(look.dp(i == step ? 34 : 18), look.dp(6));
            size.leftMargin = size.rightMargin = look.dp(3);
            dots.addView(dot, size);
        }
        column.addView(dots);
        if (step == 0) welcome(column);
        else if (step == 1) connect(column);
        else if (step == 2) pair(column);
        else yours(column);
        if (step > 0) column.addView(button("Back", false, this::back), gap(10));

        ScrollView scroll = new ScrollView(activity);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(look.canvas);
        LinearLayout holder = new LinearLayout(activity);
        holder.setGravity(Gravity.CENTER);
        holder.setPadding(look.dp(24), look.dp(24), look.dp(24), look.dp(24));
        int width = Math.min(activity.getResources().getDisplayMetrics().widthPixels - look.dp(48), look.dp(460));
        holder.addView(column, new LinearLayout.LayoutParams(width, -2));
        scroll.addView(holder, new ScrollView.LayoutParams(-1, -2));
        host.present(scroll);
    }

    private void heading(LinearLayout column, String title, String note) {
        TextView name = look.text(activity, title, 24, look.text, look.heavy);
        name.setGravity(Gravity.CENTER);
        column.addView(name, gap(22));
        TextView under = look.text(activity, note, 14, look.muted, look.regular);
        under.setGravity(Gravity.CENTER);
        column.addView(under, gap(8));
    }

    private void welcome(LinearLayout column) {
        ImageView logo = new ImageView(activity);
        logo.setImageResource(R.mipmap.ic_launcher);
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(look.dp(120), look.dp(120));
        size.gravity = Gravity.CENTER_HORIZONTAL;
        size.topMargin = look.dp(26);
        column.addView(logo, size);
        heading(column, "Welcome to KimDog Controller", "Your dashboard, games, presets and rig, from this device.");
        column.addView(words("Open KimDog Controller on your PC first, then carry on here.", 13, look.muted), gap(14));
        column.addView(button("Get Started", true, () -> { step = 1; show(); }), gap(22));
    }

    private void connect(LinearLayout column) {
        heading(column, "Connect to Your PC", "A USB cable is quickest. Wi-Fi works without one.");
        column.addView(button("Scan the QR Code on Your PC", false, () -> QrScan.open(activity, look, found -> {
            scanned = found.code;
            reach(found.address, "Wireless");
        })), gap(22));
        column.addView(words("On your PC open Settings, then Devices, and press Show QR Code.", 12, look.muted), gap(6));
        column.addView(button("USB Cable", "Wired".equals(mode), () -> reach(WIRED_URL, "Wired")), gap(16));
        column.addView(words("Turn on USB debugging on this device and allow your PC when it asks.", 12, look.muted), gap(6));
        column.addView(button("Find My PC on Wi-Fi", "Wireless".equals(mode), this::search), gap(16));
        EditText address = field("Or type its address, e.g. 192.168.1.10", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setText(typed);
        column.addView(address, tall(10));
        column.addView(button("Connect to This Address", false, () -> {
            typed = address.getText().toString().trim();
            if (typed.isEmpty()) return;
            String value = typed.startsWith("http") ? typed : "http://" + typed;
            if (value.indexOf(':', 7) < 0) value += ":8765";
            reach(value, "Wireless");
        }), gap(8));
        if (!status.isEmpty()) column.addView(words(status, 14, url.isEmpty() ? look.warning : look.live), gap(14));
        if (!url.isEmpty()) column.addView(button("Next", true, () -> { step = 2; status = ""; show(); }), gap(12));
    }

    private void search() {
        if (busy) return;
        busy = true;
        status = "Searching your network…";
        url = "";
        show();
        background(() -> {
            String found = MainActivity.discover(preferences.getString("wireless_server", ""));
            main.post(() -> {
                busy = false;
                if (found != null) reach(found, "Wireless");
                else {
                    status = "No PC found. Check both are on the same Wi-Fi, or type its address.";
                    showIf(1);
                }
            });
        });
    }

    private void reach(String address, String how) {
        if (busy) return;
        busy = true;
        url = "";
        mode = how;
        status = "Connecting…";
        showIf(1);
        background(() -> {
            String name = null;
            try {
                JSONObject pc = new JSONObject(new String(Pictures.download(address + "/api/appearance"), StandardCharsets.UTF_8));
                name = pc.optString("pcName", "your PC");
                preferences.edit().putString("pc_look", pc.toString()).apply();
            } catch (Exception unreachable) { /* Said below. */ }
            final String found = name;
            main.post(() -> {
                busy = false;
                if (found == null) status = how.equals("Wired") ? "No answer over the cable. Is it plugged in, with USB debugging on?" : "No answer at that address.";
                else {
                    url = address;
                    pcName = found;
                    status = "Connected to " + found;
                    if (!scanned.isEmpty() && step == 1) {
                        String code = scanned;
                        scanned = "";
                        step = 2;
                        status = "";
                        sendCode(code);
                        return;
                    }
                }
                showIf(1);
            });
        });
    }

    private void pair(LinearLayout column) {
        boolean paired = !preferences.getString("control_token", "").isEmpty();
        heading(column, "Pair With " + (pcName.isEmpty() ? "Your PC" : pcName),
                "Pairing lets this device change presets and wheel settings, start games and set your PC's theme.");
        if (paired) {
            column.addView(words("This device is already paired.", 14, look.live), gap(18));
            column.addView(button("Next", true, () -> { step = 3; status = ""; show(); }), gap(16));
            return;
        }
        column.addView(words("On your PC open Settings, then Devices, turn on Phone and Tablet Control, then show the QR code or the number.", 13, look.muted), gap(14));
        column.addView(button("Scan QR Code", true, () -> QrScan.open(activity, look, found -> sendCode(found.code))), gap(12));
        EditText code = field("000000", InputType.TYPE_CLASS_NUMBER);
        code.setFilters(new InputFilter[]{new InputFilter.LengthFilter(6)});
        code.setGravity(Gravity.CENTER);
        code.setTextSize(26);
        code.setTypeface(look.mono);
        column.addView(code, tall(12));
        column.addView(button("Pair", false, () -> sendCode(code.getText().toString().trim())), gap(10));
        if (!status.isEmpty()) column.addView(words(status, 13, look.warning), gap(10));
        column.addView(button("Skip for Now", false, () -> { step = 3; status = ""; show(); }), gap(18));
    }

    private void sendCode(String code) {
        if (busy) return;
        if (code.length() != 6) { status = "The code has 6 digits."; show(); return; }
        busy = true;
        status = "Pairing…";
        show();
        final String base = url;
        background(() -> {
            String token = "", problem = "Your PC did not answer.";
            try {
                HttpURLConnection connection = (HttpURLConnection) new URL(base + "/api/control/pair").openConnection();
                connection.setConnectTimeout(3000);
                connection.setReadTimeout(6000);
                connection.setRequestMethod("POST");
                connection.setDoOutput(true);
                connection.setRequestProperty("Content-Type", "application/json");
                try (OutputStream out = connection.getOutputStream()) {
                    out.write(new JSONObject().put("code", code).toString().getBytes(StandardCharsets.UTF_8));
                }
                java.io.InputStream in = connection.getResponseCode() < 400 ? connection.getInputStream() : connection.getErrorStream();
                java.util.Scanner text = new java.util.Scanner(in, "UTF-8").useDelimiter("\\A");
                JSONObject answer = new JSONObject(text.hasNext() ? text.next() : "{}");
                token = answer.optString("token", "");
                problem = answer.optString("error", problem);
                connection.disconnect();
            } catch (Exception unreachable) { /* Said below. */ }
            final String got = token, why = problem;
            main.post(() -> {
                busy = false;
                if (got.isEmpty()) status = why;
                else {
                    preferences.edit().putString("control_token", got).apply();
                    status = "";
                    if (step == 2) step = 3;
                }
                show();
            });
        });
    }

    private void yours(LinearLayout column) {
        heading(column, "Make It Yours", "You can change all of this later under Settings.");
        row(column, "Match My PC's Theme", toggle(preferences.getBoolean("match_pc", false), on -> {
            preferences.edit().putBoolean("match_pc", on).apply();
            host.restyle();
            show();
        }), 22);
        String shared = Units.from(preferences).distance;
        boolean miles = shared.equals("mi");
        LinearLayout units = new LinearLayout(activity);
        units.addView(button("mph", miles, () -> speed("mi", shared)), new LinearLayout.LayoutParams(look.dp(78), -2));
        LinearLayout.LayoutParams second = new LinearLayout.LayoutParams(look.dp(78), -2);
        second.leftMargin = look.dp(6);
        units.addView(button("km/h", !miles, () -> speed("km", shared)), second);
        row(column, "Speed", units, 10);
        row(column, "Keep Screen Awake While Driving", toggle(preferences.getBoolean("awake", true),
                on -> preferences.edit().putBoolean("awake", on).apply()), 10);
        column.addView(button("Finish Setup", true, () -> {
            preferences.edit().putBoolean("setup_done", true).apply();
            host.finished(url, mode);
        }), gap(26));
    }

    /** A speed unit other than the one shown is this device's own choice, so it stops following the PC's. */
    private void speed(String wanted, String shown) {
        SharedPreferences.Editor own = preferences.edit().putString("units", wanted.equals("mi") ? "imperial" : "metric");
        if (!wanted.equals(shown)) own.putBoolean("match_units", false);
        own.apply();
        show();
    }

    // ----- Pieces -----

    private void showIf(int wanted) { if (step == wanted) show(); }

    private void background(Runnable work) {
        Thread worker = new Thread(work, "kimdog-setup");
        worker.setDaemon(true);
        worker.start();
    }

    private interface Flip { void flipped(boolean on); }

    private Switch toggle(boolean on, Flip flip) {
        Switch control = new Switch(activity);
        control.setChecked(on);
        control.setThumbTintList(ColorStateList.valueOf(0xffffffff));
        control.setTrackTintList(new ColorStateList(new int[][]{{android.R.attr.state_checked}, {}}, new int[]{look.accent, look.muted}));
        control.setOnCheckedChangeListener((button, now) -> flip.flipped(now));
        return control;
    }

    private void row(LinearLayout column, String name, View value, int above) {
        LinearLayout row = new LinearLayout(activity);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(look.dp(60));
        row.setPadding(look.dp(16), look.dp(6), look.dp(16), look.dp(6));
        row.setBackground(look.box(look.surface, look.edge, 9));
        row.addView(words(name, 14, look.text), new LinearLayout.LayoutParams(0, -2, 1));
        row.addView(value, new LinearLayout.LayoutParams(-2, -2));
        column.addView(row, gap(above));
    }

    private EditText field(String hint, int type) {
        EditText field = new EditText(activity);
        field.setSingleLine(true);
        field.setInputType(type);
        field.setHint(hint);
        field.setTextSize(15);
        field.setTextColor(look.text);
        field.setHintTextColor(look.muted);
        field.setTypeface(look.regular);
        field.setPadding(look.dp(14), 0, look.dp(14), 0);
        field.setBackground(look.box(look.surface, look.stroke, 12));
        return field;
    }

    private TextView button(String label, boolean primary, Runnable pressed) {
        TextView button = look.text(activity, label, 15, primary ? 0xffffffff : look.text, look.semi);
        button.setGravity(Gravity.CENTER);
        button.setMinHeight(look.dp(48));
        button.setBackground(look.pressable(primary ? look.accentDeep : look.surface, primary ? look.accent : look.stroke, 12));
        button.setClickable(true);
        button.setFocusable(true);
        button.setOnClickListener(v -> pressed.run());
        return button;
    }

    private TextView words(String text, int size, int colour) {
        TextView view = look.text(activity, text, size, colour, look.regular);
        view.setGravity(Gravity.CENTER);
        if (colour == look.text) view.setGravity(Gravity.CENTER_VERTICAL);
        return view;
    }

    private LinearLayout.LayoutParams gap(int above) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-1, -2);
        params.topMargin = look.dp(above);
        return params;
    }

    private LinearLayout.LayoutParams tall(int above) {
        LinearLayout.LayoutParams params = gap(above);
        params.height = look.dp(54);
        return params;
    }
}
