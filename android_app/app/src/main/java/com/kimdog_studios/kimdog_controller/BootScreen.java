package com.kimdog_studios.kimdog_controller;

import android.app.Activity;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.os.Handler;
import android.os.Looper;
import android.util.Base64;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/** The startup screen. As on the desktop, every line is a real check and the gear shown is what answered. */
final class BootScreen {
    interface Host {
        Look look();
        void present(View view);
        void restyle();
        void account(String name, String email, Bitmap picture);
        /** The covers the PC knows, so they can be fetched and then found by name. */
        void artworkList(String json);
        /** Fetches a game's cover now and keeps it. Off the main thread. */
        void warmCover(String game);
        void enter(String url);
        void changeConnection();
    }

    private static final int WAITING = 0, RUNNING = 1, READY = 2, IDLE = 3, ATTENTION = 4;
    private static final String[] LABELS = {"Your PC", "Your Account", "Your Look", "Your Gear", "Your Games"};
    private static final int PC = 0, ACCOUNT = 1, LOOK = 2, GEAR = 3, GAMES = 4;

    private final Activity activity;
    private final SharedPreferences preferences;
    private final Host host;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final int[] state = new int[LABELS.length];
    private final String[] detail = new String[LABELS.length];
    private final List<String[]> gear = new ArrayList<>();
    private final List<Bitmap> gearPictures = new ArrayList<>();
    private String url;
    private volatile boolean gone;
    private boolean failed;

    BootScreen(Activity activity, SharedPreferences preferences, Host host, String url) {
        this.activity = activity;
        this.preferences = preferences;
        this.host = host;
        this.url = url;
        for (int i = 0; i < detail.length; i++) detail[i] = "Waiting";
    }

    void stop() {
        gone = true;
        main.removeCallbacksAndMessages(null);
    }

    void start() {
        failed = false;
        show();
        background(this::run);
    }

    private void run() {
        step(PC, RUNNING, "Connecting…");
        JSONObject pc = appearance(url);
        // The other way of reaching the same PC, or its new address if the router moved it.
        String wireless = preferences.getString("wireless_server", "");
        if (pc == null && url.equals(MainActivity.WIRED_URL) && !wireless.isEmpty()) pc = appearance(url = wireless);
        else if (pc == null && !url.equals(MainActivity.WIRED_URL)) {
            step(PC, RUNNING, "Looking for your PC…");
            String found = MainActivity.discover(url);
            if (found != null && (pc = appearance(found)) != null) {
                url = found;
                preferences.edit().putString("wireless_server", found).apply();
            }
        }
        if (gone) return;
        if (pc == null) {
            main.post(() -> { failed = true; });
            step(PC, ATTENTION, "Not found. Is KimDog Controller open on your PC?");
            return;
        }
        preferences.edit().putString("pc_look", pc.toString()).apply();
        String name = pc.optString("pcName", "Your PC");
        step(PC, READY, name + " · " + (url.equals(MainActivity.WIRED_URL) ? "USB Cable" : "Wi-Fi") + " · " + pc.optString("version"));
        boolean match = preferences.getBoolean("match_pc", false);
        main.post(() -> { if (!gone && match) { host.restyle(); show(); } });
        step(LOOK, READY, match ? "Matching " + name : "This device's own");

        CountDownLatch done = new CountDownLatch(3);
        background(() -> { account(); done.countDown(); });
        background(() -> { gear(); done.countDown(); });
        background(() -> { games(); done.countDown(); });
        try { done.await(45, TimeUnit.SECONDS); } catch (InterruptedException stopped) { return; }
        // Long enough to read the result.
        main.postDelayed(this::open, 900);
    }

    private void open() {
        if (gone) return;
        stop();
        host.enter(url);
    }

    private static JSONObject appearance(String base) {
        try { return new JSONObject(new String(Pictures.download(base + "/api/appearance"), StandardCharsets.UTF_8)); }
        catch (Exception unreachable) { return null; }
    }

    private void account() {
        step(ACCOUNT, RUNNING, "Checking sign-in…");
        try {
            String body = new String(Pictures.download(url + "/api/account/profile"), StandardCharsets.UTF_8);
            JSONObject profile = body.startsWith("{") ? new JSONObject(body) : new JSONObject();
            String name = profile.optString("name", ""), email = profile.optString("emailHint", ""), data = profile.optString("picture", "");
            Bitmap picture = null;
            if (data.startsWith("data:") && data.indexOf(',') > 0)
                picture = Pictures.small(Base64.decode(data.substring(data.indexOf(',') + 1), Base64.DEFAULT), host.look().dp(66));
            final Bitmap decoded = picture;
            main.post(() -> { if (!gone) host.account(name, email, decoded); });
            step(ACCOUNT, name.isEmpty() ? IDLE : READY, name.isEmpty() ? "Not signed in on your PC" : "Signed in as " + name);
        } catch (Exception unavailable) {
            step(ACCOUNT, IDLE, "Couldn't reach your account");
        }
    }

    private void gear() {
        step(GEAR, RUNNING, "Asking what is plugged in…");
        try {
            JSONArray devices = new JSONObject(new String(Pictures.download(url + "/api/devices"), StandardCharsets.UTF_8)).getJSONArray("devices");
            for (int i = 0; i < devices.length(); i++) {
                String name = devices.getJSONObject(i).optString("name");
                Bitmap picture = null;
                String from = Pictures.ofDevice(name);
                if (!from.isEmpty()) {
                    try { picture = Pictures.load(activity, from, host.look().dp(150)); }
                    catch (Exception none) { /* The name stands alone. */ }
                }
                final Bitmap found = picture;
                final String[] one = {name, devices.getJSONObject(i).optString("kind")};
                main.post(() -> {
                    if (gone) return;
                    gear.add(one);
                    gearPictures.add(found);
                    show();
                });
            }
            step(GEAR, devices.length() == 0 ? IDLE : READY, devices.length() == 0 ? "Nothing plugged in yet"
                    : devices.length() == 1 ? "1 device connected" : devices.length() + " devices connected");
        } catch (Exception unavailable) {
            step(GEAR, IDLE, "Couldn't ask your PC");
        }
    }

    private void games() {
        step(GAMES, RUNNING, "Looking for your games…");
        try {
            host.artworkList(new String(Pictures.download(url + "/game-artwork.json"), StandardCharsets.UTF_8));
            String body = null;
            // The first look on the PC reads its drives, which takes longer than other requests.
            for (int attempt = 0; body == null; attempt++) {
                try { body = new String(Pictures.download(url + "/api/games"), StandardCharsets.UTF_8); }
                catch (java.net.SocketTimeoutException slow) { if (attempt == 2 || gone) throw slow; }
            }
            JSONArray games = new JSONObject(body).getJSONArray("games");
            preferences.edit().putString("pc_games", games.toString()).apply();
            List<String> installed = new ArrayList<>();
            for (int i = 0; i < games.length(); i++)
                if (games.getJSONObject(i).optBoolean("installed")) installed.add(games.getJSONObject(i).optString("name"));
            for (int i = 0; i < installed.size() && !gone; i++) {
                step(GAMES, RUNNING, "Covers " + (i + 1) + " of " + installed.size() + "…");
                host.warmCover(installed.get(i));
            }
            step(GAMES, READY, installed.size() + " installed");
        } catch (Exception unavailable) {
            step(GAMES, IDLE, "Couldn't list your games");
        }
    }

    private void step(int which, int status, String words) {
        main.post(() -> {
            if (gone) return;
            state[which] = status;
            detail[which] = words;
            show();
        });
    }

    private void background(Runnable work) {
        Thread worker = new Thread(work, "kimdog-boot");
        worker.setDaemon(true);
        worker.start();
    }

    // ----- The screen -----

    void show() {
        if (gone) return;
        Look look = host.look();
        boolean wide = activity.getResources().getConfiguration().screenWidthDp >= 700;
        int finished = 0;
        String headline = null;
        for (int i = 0; i < state.length; i++) {
            if (state[i] >= READY) finished++;
            if (headline == null && state[i] == RUNNING) headline = LABELS[i] + "…";
        }
        if (failed) headline = "Cannot reach your PC";
        else if (finished == state.length) headline = "Your rig is ready";
        else if (headline == null) headline = "Starting…";

        LinearLayout hero = column();
        hero.setGravity(Gravity.CENTER_HORIZONTAL);
        ImageView logo = new ImageView(activity);
        logo.setImageResource(R.mipmap.ic_launcher);
        hero.addView(logo, new LinearLayout.LayoutParams(look.dp(wide ? 120 : 92), look.dp(wide ? 120 : 92)));
        hero.addView(centred(look, "KimDog Controller", 24, look.text, look.heavy), gap(look, 14));
        hero.addView(centred(look, headline, 14, failed ? look.warning : look.accent, look.semi), gap(look, 8));
        ProgressBar bar = new ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal);
        bar.setMax(state.length);
        bar.setProgress(finished);
        bar.setProgressTintList(ColorStateList.valueOf(look.accent));
        bar.setProgressBackgroundTintList(ColorStateList.valueOf(look.muted));
        hero.addView(bar, new LinearLayout.LayoutParams(look.dp(220), look.dp(14)));
        if (failed) {
            hero.addView(button(look, "Try Again", () -> {
                for (int i = 0; i < state.length; i++) { state[i] = WAITING; detail[i] = "Waiting"; }
                start();
            }), gap(look, 14));
            hero.addView(button(look, "Change Connection", () -> { stop(); host.changeConnection(); }), gap(look, 8));
        } else if (state[PC] == READY) hero.addView(button(look, "Open Now", this::open), gap(look, 14));

        LinearLayout side = column();
        for (int i = 0; i < LABELS.length; i++) {
            LinearLayout line = new LinearLayout(activity);
            line.setGravity(Gravity.CENTER_VERTICAL);
            line.setPadding(look.dp(14), look.dp(9), look.dp(14), look.dp(9));
            line.setBackground(look.box(look.surface, look.edge, 9));
            int colour = state[i] == READY ? look.live : state[i] == ATTENTION ? look.warning : state[i] == RUNNING ? look.accent : look.muted;
            line.addView(centred(look, state[i] == READY ? "✓" : state[i] == ATTENTION ? "!" : state[i] == IDLE ? "–" : state[i] == RUNNING ? "●" : "○",
                    16, colour, look.heavy), new LinearLayout.LayoutParams(look.dp(28), -2));
            LinearLayout words = column();
            words.addView(look.text(activity, LABELS[i], 14, look.text, look.semi));
            words.addView(look.text(activity, detail[i], 12, look.muted, look.regular));
            line.addView(words, new LinearLayout.LayoutParams(0, -2, 1));
            side.addView(line, gap(look, i == 0 ? 0 : 6));
        }
        int across = wide ? 4 : 3;
        for (int from = 0; from < gear.size(); from += across) {
            LinearLayout row = new LinearLayout(activity);
            row.setBaselineAligned(false);
            for (int i = 0; i < across; i++) {
                LinearLayout cell = column();
                LinearLayout.LayoutParams each = new LinearLayout.LayoutParams(0, -2, 1);
                if (i > 0) each.leftMargin = look.dp(6);
                if (from + i < gear.size()) {
                    cell.setPadding(look.dp(8), look.dp(8), look.dp(8), look.dp(8));
                    cell.setBackground(look.box(look.surface, look.edge, 9));
                    ImageView art = new ImageView(activity);
                    Bitmap picture = gearPictures.get(from + i);
                    if (picture != null) art.setImageBitmap(picture);
                    else art.setImageResource(R.drawable.ic_rig);
                    art.setScaleType(ImageView.ScaleType.FIT_CENTER);
                    // MOZA's square pictures carry a wide empty border.
                    float fill = picture != null && gear.get(from + i)[0].startsWith("MOZA ") ? 1.35f : 1f;
                    art.setScaleX(fill);
                    art.setScaleY(fill);
                    if (picture == null) art.setImageTintList(ColorStateList.valueOf(look.muted));
                    cell.addView(art, new LinearLayout.LayoutParams(-1, look.dp(68)));
                    TextView name = centred(look, gear.get(from + i)[0], 11, look.text, look.semi);
                    name.setLines(2);
                    cell.addView(name, gap(look, 4));
                }
                row.addView(cell, each);
            }
            side.addView(row, gap(look, 6));
        }

        LinearLayout frame = new LinearLayout(activity);
        frame.setOrientation(wide ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        frame.setGravity(Gravity.CENTER);
        frame.setPadding(look.dp(20), look.dp(20), look.dp(20), look.dp(20));
        frame.addView(hero, new LinearLayout.LayoutParams(wide ? look.dp(280) : -1, -2));
        LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(wide ? 0 : -1, -2, wide ? 1 : 0);
        if (wide) beside.leftMargin = look.dp(24);
        else beside.topMargin = look.dp(20);
        frame.addView(side, beside);

        ScrollView scroll = new ScrollView(activity);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(look.canvas);
        scroll.addView(frame, new ScrollView.LayoutParams(-1, -2));
        host.present(scroll);
    }

    private LinearLayout column() {
        LinearLayout column = new LinearLayout(activity);
        column.setOrientation(LinearLayout.VERTICAL);
        return column;
    }

    private TextView centred(Look look, String text, int size, int colour, android.graphics.Typeface face) {
        TextView view = look.text(activity, text, size, colour, face);
        view.setGravity(Gravity.CENTER);
        return view;
    }

    private TextView button(Look look, String label, Runnable pressed) {
        TextView button = centred(look, label, 14, look.text, look.semi);
        button.setMinHeight(look.dp(44));
        button.setMinWidth(look.dp(220));
        button.setBackground(look.pressable(look.raised, look.stroke, 10));
        button.setClickable(true);
        button.setFocusable(true);
        button.setOnClickListener(v -> pressed.run());
        return button;
    }

    private static LinearLayout.LayoutParams gap(Look look, int above) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-1, -2);
        params.topMargin = look.dp(above);
        return params;
    }
}
