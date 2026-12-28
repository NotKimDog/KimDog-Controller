package com.kimdog_studios.kimdog_controller;

import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.os.Handler;
import android.os.Looper;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Supplier;

/**
 * Changes things on the PC: the wheel base preset and main settings, the lights and games. The PC
 * allows it only after it is switched on there and this device has been paired with its code.
 */
final class RigPage {
    private static final String TOKEN = "control_token";
    private static final long REFRESH_MS = 2000, PRESS_SETTLE_MS = 350;

    private final Context context;
    private final Look look;
    private final Supplier<String> server, account;
    private final SharedPreferences preferences;
    private final boolean twoColumns;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService network = Executors.newSingleThreadExecutor();
    private final ScrollView scroll;
    private final LinearLayout page, tabs, list;
    private JSONObject rig;
    private JSONArray presets;
    /** What the preset list was last fetched for, so it is asked for again only when that changes. */
    private String presetsFor = "";
    private String tab;
    private String filter = "";
    private String shown = "";
    private String problem = "";
    private boolean stopped;
    private int busy;
    private Runnable pendingPress;

    private final Runnable poll = new Runnable() {
        @Override public void run() {
            load();
            main.postDelayed(this, REFRESH_MS);
        }
    };

    RigPage(Context context, Look look, Supplier<String> server, Supplier<String> account, SharedPreferences preferences, boolean twoColumns) {
        this.context = context;
        this.look = look;
        this.server = server;
        this.account = account;
        this.preferences = preferences;
        this.twoColumns = twoColumns;
        scroll = new ScrollView(context);
        scroll.setVerticalScrollBarEnabled(false);
        list = new LinearLayout(context);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(0, 0, 0, look.dp(12));
        scroll.addView(list);
        tab = preferences.getString("rig_tab", "presets");
        if (tab.equals("games")) tab = "presets";
        tabs = new LinearLayout(context);
        tabs.setPadding(0, look.dp(8), 0, 0);
        page = column();
        page.addView(tabs, new LinearLayout.LayoutParams(-1, -2));
        page.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        note("Rig", "Asking your PC…");
        main.post(poll);
    }

    View view() { return page; }

    void stop() {
        stopped = true;
        main.removeCallbacksAndMessages(null);
        network.shutdownNow();
    }

    // ----- Talking to the PC -----

    private static final class Answer {
        final int status;
        final JSONObject body;
        Answer(int status, JSONObject body) { this.status = status; this.body = body; }
    }

    private Answer ask(String path, JSONObject send) {
        HttpURLConnection connection = null;
        try {
            connection = (HttpURLConnection) new URL(server.get() + "/api/control/" + path).openConnection();
            connection.setConnectTimeout(3000);
            connection.setReadTimeout(8000);
            connection.setUseCaches(false);
            String token = preferences.getString(TOKEN, "");
            if (!token.isEmpty()) connection.setRequestProperty("Authorization", "Bearer " + token);
            if (send != null) {
                byte[] bytes = send.toString().getBytes(StandardCharsets.UTF_8);
                connection.setRequestMethod("POST");
                connection.setDoOutput(true);
                connection.setFixedLengthStreamingMode(bytes.length);
                connection.setRequestProperty("Content-Type", "application/json");
                try (OutputStream out = connection.getOutputStream()) { out.write(bytes); }
            }
            int status = connection.getResponseCode();
            InputStream in = status < 400 ? connection.getInputStream() : connection.getErrorStream();
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            if (in != null) {
                byte[] buffer = new byte[4096];
                int count;
                while ((count = in.read(buffer)) >= 0) all.write(buffer, 0, count);
                in.close();
            }
            String text = new String(all.toByteArray(), StandardCharsets.UTF_8);
            return new Answer(status, text.startsWith("{") ? new JSONObject(text) : new JSONObject());
        } catch (Exception unreachable) {
            return new Answer(0, new JSONObject());
        } finally {
            if (connection != null) connection.disconnect();
        }
    }

    private void run(Runnable work) {
        if (!stopped) network.execute(work);
    }

    private void later(Runnable work) {
        main.post(() -> { if (!stopped) work.run(); });
    }

    private void load() {
        if (busy > 0 || pendingPress != null) return;
        busy++;
        run(() -> {
            Answer status = ask("status", null);
            boolean enabled = status.body.optBoolean("enabled", false);
            boolean paired = !preferences.getString(TOKEN, "").isEmpty();
            Answer now = status.status == 200 && enabled && paired ? ask("rig", null) : null;
            boolean ready = now != null && now.status == 200;
            String wanted = ready ? presetKey(now.body) : "";
            Answer library = ready && (presets == null || !wanted.equals(presetsFor)) ? ask("presets", null) : null;
            later(() -> {
                busy--;
                if (library != null && library.status == 200) {
                    presets = library.body.optJSONArray("presets");
                    presetsFor = wanted;
                }
                if (status.status == 0) showOnce("lost", () -> note("Rig", "Cannot reach your PC. Trying again…"));
                else if (status.status != 200) showOnce("old", () -> note("Rig", "Update KimDog Controller on your PC to control it from here."));
                else if (!enabled) showOnce("off", () -> note("Turn It On on Your PC",
                        "In KimDog Controller on your PC, open Settings, then Devices, and allow paired devices to control the rig."));
                else if (now == null || now.status == 401) {
                    preferences.edit().remove(TOKEN).apply();
                    showOnce("pair", this::pairing);
                } else if (now.status == 200) show(now.body);
            });
        });
    }

    /** Changes when the preset in use, its values or the running game do. */
    private static String presetKey(JSONObject rig) {
        JSONObject base = rig.optJSONObject("wheelbase");
        return rig.optString("runningGame") + "|" + (base == null ? "" : base.optString("presetId") + base.optString("settings"));
    }

    private void act(JSONObject action) {
        busy++;
        run(() -> {
            Answer answer = ask("do", action);
            later(() -> {
                busy--;
                problem = answer.status == 200 ? "" : answer.body.optString("error", "Your PC did not answer.");
                shown = "";
                if (answer.status == 200) show(answer.body);
                else if (rig != null) show(rig);
            });
        });
    }

    private void act(String name, String key, Object value) {
        try {
            JSONObject action = new JSONObject().put("action", name);
            if (key != null) action.put(key, value);
            act(action);
        } catch (Exception never) { /* Only plain values are put in. */ }
    }

    // ----- Screens -----

    private void showOnce(String name, Runnable draw) {
        if (name.equals(shown)) return;
        shown = name;
        tabs.setVisibility(View.GONE);
        draw.run();
    }

    private void note(String title, String text) {
        list.removeAllViews();
        card(list, title).addView(words(text, 13, look.muted), gap(10));
    }

    private void pairing() {
        list.removeAllViews();
        LinearLayout card = card(list, "Pair With Your PC");
        card.addView(words("On your PC open Settings, then Devices. Scan its QR code, or type the 6-digit number.", 13, look.muted), gap(10));
        EditText code = new EditText(context);
        code.setInputType(InputType.TYPE_CLASS_NUMBER);
        code.setFilters(new InputFilter[]{new InputFilter.LengthFilter(6)});
        code.setTextColor(look.text);
        code.setHintTextColor(look.muted);
        code.setHint("000000");
        code.setTypeface(look.mono);
        code.setTextSize(28);
        code.setGravity(Gravity.CENTER);
        code.setBackground(look.box(look.raised, look.stroke, 10));
        LinearLayout.LayoutParams field = gap(12);
        field.height = look.dp(62);
        card.addView(code, field);
        TextView result = words("", 13, look.warning);
        final View[] send = new View[1];
        card.addView(button("Scan QR Code", true, () -> QrScan.open((android.app.Activity) context, look, found -> {
            code.setText(found.code);
            send[0].performClick();
        })), gap(10));
        card.addView(send[0] = button("Pair", false, () -> {
            String typed = code.getText().toString().trim();
            if (typed.length() != 6) { result.setText("The code has 6 digits."); return; }
            result.setText("Pairing…");
            run(() -> {
                Answer answer;
                try { answer = ask("pair", new JSONObject().put("code", typed)); }
                catch (Exception never) { return; }
                later(() -> {
                    String token = answer.body.optString("token", "");
                    if (token.isEmpty()) result.setText(answer.body.optString("error", "Your PC did not answer."));
                    else {
                        preferences.edit().putString(TOKEN, token).apply();
                        shown = "";
                        load();
                    }
                });
            });
        }), gap(10));
        card.addView(result, gap(8));
    }

    private void open(String next) {
        tab = next;
        preferences.edit().putString("rig_tab", next).apply();
        shown = "";
        problem = "";
        scroll.scrollTo(0, 0);
        if (rig != null) show(rig);
        load();
    }

    private void show(JSONObject next) {
        rig = next;
        JSONObject base = next.optJSONObject("wheelbase");
        String running = next.isNull("runningGame") ? "" : next.optString("runningGame", "");
        // Only what the open tab shows, so warming motors do not redraw the preset list.
        String showing = tab.equals("presets") ? (base == null ? "" : base.optString("presetId")) + presets + filter
                : tab.equals("wheel") ? String.valueOf(base)
                : next.optString("lightsPaused") + next.optString("temperatures") + next.optString("devices");
        String signature = tab + "|" + showing + problem;
        if (signature.equals(shown)) return;
        shown = signature;

        tabBar();
        list.removeAllViews();
        if (!problem.isEmpty()) card(list, "That Did Not Work").addView(words(problem, 13, look.warning), gap(10));
        if (tab.equals("presets")) presetsTab(base, running);
        else if (tab.equals("wheel")) wheelTab(base);
        else rigTab(next);
    }

    private void tabBar() {
        String[][] all = {{"presets", "Presets"}, {"wheel", "Wheel Settings"}, {"rig", "Rig & Lights"}};
        tabs.removeAllViews();
        tabs.setVisibility(View.VISIBLE);
        for (int i = 0; i < all.length; i++) {
            String id = all[i][0];
            LinearLayout.LayoutParams each = new LinearLayout.LayoutParams(0, -1, 1);
            if (i > 0) each.leftMargin = look.dp(6);
            tabs.addView(button(all[i][1], id.equals(tab), () -> { if (!id.equals(tab)) open(id); }), each);
        }
    }

    // ----- Presets -----

    private void presetsTab(JSONObject base, String running) {
        if (base == null) { noBase(); return; }
        LinearLayout top = card(list, "In Use: " + base.optString("presetName", "None"));
        top.addView(words("A preset is a saved set of settings for your " + base.optString("name", "wheel base")
                + ". Tap one to see what it sets before using it.", 13, look.muted), gap(8));
        if (presets == null) { top.addView(words("Fetching your presets…", 13, look.muted), gap(8)); return; }

        int forGame = 0, yours = 0;
        for (int i = 0; i < presets.length(); i++) {
            if (presets.optJSONObject(i).optBoolean("forGame")) forGame++;
            if (yours(presets.optJSONObject(i))) yours++;
        }
        String chosenFilter = filter.isEmpty() || (filter.equals("game") && forGame == 0)
                ? (forGame > 0 ? "game" : "all") : filter;
        LinearLayout filters = new LinearLayout(context);
        if (forGame > 0) chip(filters, "For " + running + " (" + forGame + ")", "game", chosenFilter);
        chip(filters, "All (" + presets.length() + ")", "all", chosenFilter);
        chip(filters, "Yours (" + yours + ")", "yours", chosenFilter);
        list.addView(filters, gap(8));

        String inUse = base.optString("presetId");
        List<View> cards = new ArrayList<>();
        for (int i = 0; i < presets.length(); i++) {
            JSONObject preset = presets.optJSONObject(i);
            if (chosenFilter.equals("game") && !preset.optBoolean("forGame")) continue;
            if (chosenFilter.equals("yours") && !yours(preset)) continue;
            cards.add(presetCard(preset, preset.optString("id").equals(inUse)));
        }
        if (cards.isEmpty()) card(list, "Nothing Here").addView(words("Presets you make or save on your PC show here.", 13, look.muted), gap(8));
        else grid(cards, twoColumns ? 3 : 2);
    }

    private void chip(LinearLayout row, String label, String id, String chosen) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-2, -2);
        if (row.getChildCount() > 0) params.leftMargin = look.dp(6);
        row.addView(button(label, id.equals(chosen), () -> { filter = id; shown = ""; show(rig); }), params);
    }

    /** The same rule as the desktop: made here, signed with your name, or an unofficial one named after you. */
    private boolean yours(JSONObject preset) {
        if (preset.optBoolean("builtIn")) return false;
        if (!preset.optBoolean("imported")) return true;
        String me = account.get(), author = preset.optString("author");
        if (me.isEmpty()) return false;
        return author.equals(me) || (preset.optBoolean("unofficial") && author.isEmpty()
                && preset.optString("name").toLowerCase(Locale.ROOT).contains(me.toLowerCase(Locale.ROOT)));
    }

    private String by(JSONObject preset) {
        if (preset.optBoolean("builtIn")) return "KimDog Studios";
        String author = preset.optString("author");
        if (author.equalsIgnoreCase("moza")) return "Moza Racing";
        if (!author.isEmpty()) return author;
        if (yours(preset)) return account.get().isEmpty() ? "You" : account.get();
        return preset.optBoolean("unofficial") ? "Community" : "Moza Racing";
    }

    private View presetCard(JSONObject preset, boolean inUse) {
        LinearLayout card = column();
        card.setPadding(look.dp(14), look.dp(12), look.dp(14), look.dp(12));
        card.setBackground(look.pressable(inUse ? look.accentSoft : look.surface, inUse ? look.accent : look.stroke, 9));
        TextView name = look.text(context, preset.optString("name"), 14, look.text, look.semi);
        name.setLines(2);
        name.setEllipsize(TextUtils.TruncateAt.END);
        card.addView(name);
        card.addView(words(inUse ? "In use now" : "By " + by(preset), 12, inUse ? look.accent : look.muted), gap(4));
        card.setClickable(true);
        card.setFocusable(true);
        card.setOnClickListener(v -> preview(preset, inUse));
        return card;
    }

    /** What a preset would set, before it moves anything. */
    private void preview(JSONObject preset, boolean inUse) {
        StringBuilder text = new StringBuilder("By ").append(by(preset));
        String description = preset.optString("description").trim();
        if (!description.isEmpty()) text.append("\n\n").append(description);
        JSONArray settings = preset.optJSONArray("settings");
        if (settings != null && settings.length() > 0) text.append("\n");
        for (int i = 0; settings != null && i < settings.length(); i++) {
            JSONObject setting = settings.optJSONObject(i);
            text.append("\n").append(setting.optString("label")).append(":  ")
                    .append(setting.optInt("value")).append(setting.optString("unit"));
        }
        AlertDialog.Builder dialog = dialog(preset.optString("name"), text.toString());
        if (inUse) dialog.setPositiveButton("Close", null);
        else dialog.setPositiveButton("Use This Preset", (d, which) -> act("preset", "id", preset.optString("id")))
                .setNegativeButton("Cancel", null);
        dialog.show();
    }

    // ----- Wheel settings -----

    private void noBase() {
        card(list, "No Wheel Base").addView(words("No wheel base is connected to your PC.", 13, look.muted), gap(8));
    }

    private void wheelTab(JSONObject base) {
        if (base == null) { noBase(); return; }
        boolean canChange = base.optBoolean("canChange", false);
        LinearLayout top = card(list, base.optString("name", "Wheel Base") + "  ·  " + base.optString("presetName"));
        top.addView(words(canChange
                ? "Each press is saved into this preset and sent to the wheel straight away."
                : "This preset is built in, so it cannot be changed. Pick one of yours to adjust these.",
                13, canChange ? look.muted : look.warning), gap(8));
        if (!canChange) top.addView(button("Choose One of Yours", true, () -> { filter = "yours"; open("presets"); }), gap(10));

        LinearLayout[] columns = columns();
        JSONArray settings = base.optJSONArray("settings");
        LinearLayout card = null;
        String group = "";
        for (int i = 0; settings != null && i < settings.length(); i++) {
            JSONObject setting = settings.optJSONObject(i);
            if (!setting.optString("group").equals(group)) {
                group = setting.optString("group");
                card = card(columns[group.equals("Wheel Feel") ? 1 : 0], group);
            }
            stepper(card, setting, canChange);
        }
        LinearLayout centre = card(columns[1], "Centre");
        centre.addView(words("Sets where the wheel is now as straight ahead.", 12, look.muted), gap(8));
        centre.addView(button("Centre Wheel", false, () -> confirm("Centre Wheel",
                "Hold the wheel straight ahead. Where it is now becomes the centre.", () -> act("centre", null, null))), gap(10));
    }

    /** A value with a button either side; each press is one step, so a stray touch cannot swing it. */
    private void stepper(LinearLayout card, JSONObject setting, boolean canChange) {
        String key = setting.optString("key"), unit = setting.optString("unit");
        int min = setting.optInt("min"), max = setting.optInt("max"), step = setting.optInt("step", 1);
        int[] value = {setting.optInt("value")};
        LinearLayout row = new LinearLayout(context);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout naming = column();
        naming.addView(words(setting.optString("label"), 14, look.text));
        naming.addView(words(setting.optString("help"), 11, look.muted), gap(2));
        LinearLayout.LayoutParams named = new LinearLayout.LayoutParams(0, -2, 1);
        named.rightMargin = look.dp(8);
        row.addView(naming, named);
        TextView shownValue = words(value[0] + unit, 16, look.text);
        shownValue.setTypeface(look.mono);
        shownValue.setGravity(Gravity.CENTER);
        for (int direction : new int[]{-1, 1}) {
            View press = button(direction < 0 ? "−" : "+", false, () -> {
                int next = Math.max(min, Math.min(max, value[0] + direction * step));
                if (next == value[0]) return;
                value[0] = next;
                shownValue.setText(next + unit);
                if (pendingPress != null) main.removeCallbacks(pendingPress);
                pendingPress = () -> {
                    pendingPress = null;
                    try { act(new JSONObject().put("action", "wheel").put("key", key).put("value", value[0])); }
                    catch (Exception never) { /* Only plain values are put in. */ }
                };
                main.postDelayed(pendingPress, PRESS_SETTLE_MS);
            });
            press.setEnabled(canChange);
            press.setAlpha(canChange ? 1f : 0.4f);
            if (direction > 0) row.addView(shownValue, new LinearLayout.LayoutParams(look.dp(64), -2));
            row.addView(press, new LinearLayout.LayoutParams(look.dp(48), look.dp(44)));
        }
        card.addView(row, gap(14));
    }

    // ----- Rig and lights -----

    private void rigTab(JSONObject rig) {
        LinearLayout[] columns = columns();

        LinearLayout lighting = card(columns[0], "Lighting");
        Switch lights = new Switch(context);
        lights.setChecked(!rig.optBoolean("lightsPaused", false));
        lights.setThumbTintList(ColorStateList.valueOf(0xffffffff));
        lights.setTrackTintList(new ColorStateList(new int[][]{{android.R.attr.state_checked}, {}}, new int[]{look.accent, look.muted}));
        lights.setOnCheckedChangeListener((button, on) -> act("lights", "paused", !on));
        row(lighting, "Rig Lights", lights);
        lighting.addView(words("Turns the lights KimDog Controller runs on your rig on or off.", 12, look.muted), gap(2));

        LinearLayout temperatures = card(columns[0], "Wheel Base Temperatures");
        JSONObject heat = rig.optJSONObject("temperatures");
        if (heat == null) temperatures.addView(words("Your base is not reporting temperatures.", 13, look.muted), gap(8));
        String[][] parts = {{"motor", "Motor"}, {"mosfet", "MOSFET (motor power)"}, {"controller", "Controller board"}};
        for (String[] part : parts) {
            if (heat == null || heat.isNull(part[0])) continue;
            TextView value = words(Units.from(preferences).degrees(heat.optDouble(part[0])), 14, look.live);
            value.setTypeface(look.mono);
            row(temperatures, part[1], value);
        }

        LinearLayout connected = card(columns[1], "Connected to Your PC");
        JSONArray devices = rig.optJSONArray("devices");
        if (devices == null || devices.length() == 0) connected.addView(words("Nothing connected.", 13, look.muted), gap(8));
        for (int i = 0; devices != null && i < devices.length(); i++) {
            JSONObject device = devices.optJSONObject(i);
            TextView kind = words(kindName(device.optString("kind")), 12, look.muted);
            row(connected, device.optString("name"), kind);
        }
    }

    private static String kindName(String kind) {
        switch (kind) {
            case "wheelbase": return "Wheel base";
            case "wheel": return "Steering wheel";
            case "pedals": return "Pedals";
            case "shifter": return "Shifter";
            case "handbrake": return "Handbrake";
            case "stalks": return "Stalks";
            case "meter": return "Dash";
            case "farming_control_panel": return "Control panel";
            case "vibration_module": return "Vibration";
            case "ambient_controller": return "Lighting";
            default: return "Other";
        }
    }

    // ----- Pieces -----

    private LinearLayout column() {
        LinearLayout column = new LinearLayout(context);
        column.setOrientation(LinearLayout.VERTICAL);
        return column;
    }

    /** Two columns side by side in landscape, one under the other in portrait. */
    private LinearLayout[] columns() {
        LinearLayout line = new LinearLayout(context);
        line.setOrientation(twoColumns ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        line.setBaselineAligned(false);
        LinearLayout first = column(), second = column();
        line.addView(first, twoColumns ? new LinearLayout.LayoutParams(0, -2, 1) : new LinearLayout.LayoutParams(-1, -2));
        LinearLayout.LayoutParams beside = twoColumns ? new LinearLayout.LayoutParams(0, -2, 1) : new LinearLayout.LayoutParams(-1, -2);
        if (twoColumns) beside.leftMargin = look.dp(10);
        line.addView(second, beside);
        list.addView(line);
        return new LinearLayout[]{first, second};
    }

    /** Equal cells, so a long list reads in rows. */
    private void grid(List<View> cells, int across) {
        for (int start = 0; start < cells.size(); start += across) {
            LinearLayout row = new LinearLayout(context);
            row.setBaselineAligned(false);
            for (int i = 0; i < across; i++) {
                View cell = start + i < cells.size() ? cells.get(start + i) : new View(context);
                LinearLayout.LayoutParams each = new LinearLayout.LayoutParams(0, -2, 1);
                if (i > 0) each.leftMargin = look.dp(8);
                row.addView(cell, each);
            }
            list.addView(row, gap(8));
        }
    }

    private LinearLayout card(LinearLayout parent, String title) {
        LinearLayout card = column();
        card.setPadding(look.dp(16), look.dp(14), look.dp(16), look.dp(16));
        card.setBackground(look.box(look.surface, look.edge, 8));
        card.addView(look.text(context, title, 15, look.text, look.heavy));
        parent.addView(card, gap(8));
        return card;
    }

    private TextView words(String text, int size, int colour) {
        return look.text(context, text, size, colour, look.regular);
    }

    private LinearLayout.LayoutParams gap(int above) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-1, -2);
        params.topMargin = look.dp(above);
        return params;
    }

    private void row(LinearLayout card, String name, View value) {
        LinearLayout row = new LinearLayout(context);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(look.dp(40));
        row.addView(words(name, 14, look.text), new LinearLayout.LayoutParams(0, -2, 1));
        row.addView(value, new LinearLayout.LayoutParams(-2, -2));
        card.addView(row, gap(4));
    }

    private TextView button(String label, boolean chosen, Runnable pressed) {
        TextView button = look.text(context, label, 14, chosen ? look.accent : look.text, look.semi);
        button.setGravity(Gravity.CENTER);
        button.setMinHeight(look.dp(44));
        button.setPadding(look.dp(10), look.dp(8), look.dp(10), look.dp(8));
        button.setBackground(look.pressable(chosen ? look.accentSoft : look.raised, chosen ? look.accent : look.stroke, 9));
        button.setClickable(true);
        button.setFocusable(true);
        button.setOnClickListener(v -> pressed.run());
        return button;
    }

    private AlertDialog.Builder dialog(String title, String message) {
        return new AlertDialog.Builder(context, look.light ? android.R.style.Theme_Material_Light_Dialog_Alert : android.R.style.Theme_Material_Dialog_Alert)
                .setTitle(title)
                .setMessage(message);
    }

    private void confirm(String title, String message, Runnable yes) {
        dialog(title, message)
                .setPositiveButton("Yes", (d, which) -> yes.run())
                .setNegativeButton("Cancel", null)
                .show();
    }
}
