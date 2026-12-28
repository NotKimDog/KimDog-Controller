package com.kimdog_studios.kimdog_controller;

import android.app.AlertDialog;
import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Supplier;

/** The desktop's Games page: what is running, what is installed and what KimDog supports. */
final class GamesPage {
    private static final long REFRESH_MS = 3000;

    private final Context context;
    private final Look look;
    private final Supplier<String> server;
    private final BiConsumer<String, ImageView> picture;
    private final Consumer<String> start;
    private final int across;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService network = Executors.newSingleThreadExecutor();
    private final ScrollView scroll;
    private final LinearLayout list;
    private JSONArray games;
    private String filter = "installed";
    private String shown = "";
    private boolean stopped, loading;

    private final Runnable poll = new Runnable() {
        @Override public void run() {
            load();
            main.postDelayed(this, REFRESH_MS);
        }
    };

    GamesPage(Context context, Look look, Supplier<String> server, BiConsumer<String, ImageView> picture,
              Consumer<String> start, String remembered, int widthDp) {
        this.context = context;
        this.look = look;
        this.server = server;
        this.picture = picture;
        this.start = start;
        across = Math.max(1, Math.min(3, widthDp / 280));
        scroll = new ScrollView(context);
        scroll.setVerticalScrollBarEnabled(false);
        list = new LinearLayout(context);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(0, 0, 0, look.dp(12));
        scroll.addView(list);
        // What the startup screen read shows at once, and is brought up to date from there.
        try {
            games = new JSONArray(remembered);
            show();
        } catch (org.json.JSONException notYet) {
            card("Games").addView(words("Looking for your games…", 13, look.muted), gap(8));
        }
        main.post(poll);
    }

    View view() { return scroll; }

    void stop() {
        stopped = true;
        main.removeCallbacksAndMessages(null);
        network.shutdownNow();
    }

    /** Draws the list again, for pictures that have only now become available. */
    void redraw() {
        shown = "";
        if (games != null) show();
    }

    private void load() {
        if (loading || stopped) return;
        loading = true;
        final String base = server.get();
        network.execute(() -> {
            JSONArray heard = null;
            int status = 0;
            HttpURLConnection connection = null;
            try {
                connection = (HttpURLConnection) new URL(base + "/api/games").openConnection();
                connection.setConnectTimeout(3000);
                // The first look for installed games takes the PC a while.
                connection.setReadTimeout(30000);
                status = connection.getResponseCode();
                if (status == 200) {
                    ByteArrayOutputStream all = new ByteArrayOutputStream();
                    try (InputStream in = connection.getInputStream()) {
                        byte[] buffer = new byte[4096];
                        int count;
                        while ((count = in.read(buffer)) >= 0) all.write(buffer, 0, count);
                    }
                    heard = new JSONObject(new String(all.toByteArray(), StandardCharsets.UTF_8)).optJSONArray("games");
                }
            } catch (Exception unreachable) { /* Said below. */ }
            finally { if (connection != null) connection.disconnect(); }
            final JSONArray found = heard;
            final int answer = status;
            main.post(() -> {
                loading = false;
                if (stopped) return;
                if (found != null) {
                    games = found;
                    show();
                } else if (games == null) {
                    list.removeAllViews();
                    card("Games").addView(words(answer == 0 ? "Cannot reach your PC. Trying again…"
                            : "Update KimDog Controller on your PC to see your games here.", 13, look.muted), gap(8));
                }
            });
        });
    }

    private static boolean in(JSONObject game, String filter) {
        switch (filter) {
            case "installed": return game.optBoolean("installed");
            case "telemetry": return game.optBoolean("telemetry");
            case "running": return game.optBoolean("running");
            default: return true;
        }
    }

    private void show() {
        String signature = filter + games;
        if (signature.equals(shown)) return;
        shown = signature;
        list.removeAllViews();

        JSONObject running = null;
        for (int i = 0; i < games.length(); i++)
            if (games.optJSONObject(i).optBoolean("running")) { running = games.optJSONObject(i); break; }
        LinearLayout now = card(running == null ? "No Game Running" : "Running Now");
        if (running == null) now.addView(words("Start one below, or on your PC.", 13, look.muted), gap(8));
        else now.addView(row(running, 112, 68), gap(10));

        String[][] filters = {{"installed", "Installed"}, {"telemetry", "With Telemetry"}, {"running", "Running"}, {"all", "All Supported"}};
        LinearLayout chips = new LinearLayout(context);
        for (String[] one : filters) {
            int count = 0;
            for (int i = 0; i < games.length(); i++) if (in(games.optJSONObject(i), one[0])) count++;
            boolean chosen = one[0].equals(filter);
            TextView chip = look.text(context, one[1] + " (" + count + ")", 13, chosen ? look.accent : look.text, look.semi);
            chip.setGravity(Gravity.CENTER);
            chip.setMinHeight(look.dp(44));
            chip.setPadding(look.dp(8), 0, look.dp(8), 0);
            chip.setBackground(look.pressable(chosen ? look.accentSoft : look.raised, chosen ? look.accent : look.stroke, 9));
            chip.setClickable(true);
            chip.setOnClickListener(v -> { filter = one[0]; show(); });
            LinearLayout.LayoutParams each = new LinearLayout.LayoutParams(0, -2, 1);
            if (chips.getChildCount() > 0) each.leftMargin = look.dp(6);
            chips.addView(chip, each);
        }
        list.addView(chips, gap(8));

        List<View> cells = new ArrayList<>();
        for (int i = 0; i < games.length(); i++) {
            JSONObject game = games.optJSONObject(i);
            if (!in(game, filter)) continue;
            View cell = row(game, 76, 48);
            cell.setPadding(look.dp(10), look.dp(10), look.dp(10), look.dp(10));
            cell.setBackground(look.pressable(look.surface, game.optBoolean("running") ? look.accent : look.stroke, 9));
            cells.add(cell);
        }
        if (cells.isEmpty()) card("Nothing Here").addView(words(filter.equals("running") ? "No games are running." : "No games match.", 13, look.muted), gap(8));
        for (int from = 0; from < cells.size(); from += across) {
            LinearLayout line = new LinearLayout(context);
            line.setBaselineAligned(false);
            for (int i = 0; i < across; i++) {
                boolean there = from + i < cells.size();
                LinearLayout.LayoutParams each = new LinearLayout.LayoutParams(0, -2, 1);
                if (i > 0) each.leftMargin = look.dp(8);
                line.addView(there ? cells.get(from + i) : new View(context), each);
            }
            list.addView(line, gap(8));
        }
    }

    /** A game's picture, name and what is true of it. Tapping it says more. */
    private View row(JSONObject game, int wide, int tall) {
        LinearLayout row = new LinearLayout(context);
        row.setGravity(Gravity.CENTER_VERTICAL);
        ImageView art = new ImageView(context);
        art.setScaleType(ImageView.ScaleType.CENTER_CROP);
        art.setBackground(look.box(look.raised, look.stroke, 7));
        art.setClipToOutline(true);
        picture.accept(game.optString("name"), art);
        row.addView(art, new LinearLayout.LayoutParams(look.dp(wide), look.dp(tall)));
        LinearLayout words = new LinearLayout(context);
        words.setOrientation(LinearLayout.VERTICAL);
        TextView name = look.text(context, game.optString("name"), 14, look.text, look.semi);
        name.setMaxLines(2);
        name.setEllipsize(TextUtils.TruncateAt.END);
        words.addView(name);
        TextView about = words(tags(game), 11, game.optBoolean("running") ? look.live : look.muted);
        storeLogo(about, game.optString("store"));
        words.addView(about, gap(3));
        LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(0, -2, 1);
        beside.leftMargin = look.dp(10);
        row.addView(words, beside);
        row.setClickable(true);
        row.setFocusable(true);
        row.setOnClickListener(v -> details(game));
        return row;
    }

    /** The mark of the store a game came from, in front of what is true of it. */
    private void storeLogo(TextView beside, String store) {
        int mark = store.equals("steam") ? R.drawable.store_steam : store.equals("epic") ? R.drawable.store_epic
                : store.equals("xbox") ? R.drawable.store_xbox : 0;
        if (mark == 0) return;
        android.graphics.drawable.Drawable logo = context.getDrawable(mark).mutate();
        logo.setTint(look.text);
        logo.setBounds(0, 0, look.dp(14), look.dp(14));
        beside.setCompoundDrawables(logo, null, null, null);
        beside.setCompoundDrawablePadding(look.dp(6));
        beside.setGravity(Gravity.CENTER_VERTICAL);
    }

    private static String tags(JSONObject game) {
        String first = game.optBoolean("running") ? "Running" : game.optBoolean("installed") ? "Installed" : "Not installed";
        return first + (game.optBoolean("telemetry") ? "  ·  Telemetry" : "");
    }

    private void details(JSONObject game) {
        StringBuilder text = new StringBuilder(game.optBoolean("running") ? "Running now." : game.optBoolean("installed")
                ? "Installed on your PC." : "Not installed on your PC.");
        if (!game.optBoolean("telemetry")) text.append("\n\nKimDog does not read telemetry from this game.");
        else {
            String setup = game.optString("setup");
            text.append("\n\nTelemetry supported. ").append(setup.equals("automatic") ? "KimDog Controller sets it up for you."
                    : setup.equals("built_in") ? "Nothing to set up." : "Needs setting up on your PC.");
            if (!game.isNull("notes")) text.append("\n\n").append(game.optString("notes"));
        }
        AlertDialog.Builder dialog = new AlertDialog.Builder(context, look.light ? android.R.style.Theme_Material_Light_Dialog_Alert : android.R.style.Theme_Material_Dialog_Alert)
                .setTitle(game.optString("name"))
                .setMessage(text.toString());
        if (game.optBoolean("canLaunch") && !game.optBoolean("running"))
            dialog.setPositiveButton("▶ Play", (d, which) -> start.accept(game.optString("id"))).setNegativeButton("Cancel", null);
        else dialog.setPositiveButton("Close", null);
        dialog.show();
    }

    private LinearLayout card(String title) {
        LinearLayout card = new LinearLayout(context);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(look.dp(16), look.dp(14), look.dp(16), look.dp(16));
        card.setBackground(look.box(look.surface, look.edge, 8));
        card.addView(look.text(context, title, 15, look.text, look.heavy));
        list.addView(card, gap(8));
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
}
