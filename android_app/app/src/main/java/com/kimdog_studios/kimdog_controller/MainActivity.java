package com.kimdog_studios.kimdog_controller;

import android.app.Activity;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Base64;
import android.net.Uri;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicBoolean;

public final class MainActivity extends Activity implements TelemetryClient.Listener {
    private static final String WIRED_URL = "http://127.0.0.1:8765";
    /** The PC sends at least this often while it is there; longer than this and the numbers are old. */
    private static final long STALE_AFTER_MS = 6000;

    private enum Screen { CHOOSE, SEARCH, APP }
    private enum Page { DRIVE, DATA, SETTINGS }

    private final Handler main = new Handler(Looper.getMainLooper());
    private final AtomicBoolean renderPosted = new AtomicBoolean(false);
    private final Map<String, String> artworkUrls = new ConcurrentHashMap<>();
    private final Map<String, Bitmap> artworkCache = new ConcurrentHashMap<>();

    private Look look;
    private Screen screen = Screen.CHOOSE;
    private Page page = Page.DRIVE;
    private TelemetryClient client;
    private String serverUrl = "";
    private String accountName = "";
    private String accountEmail = "";
    private Bitmap accountPicture;
    private FrameLayout appRoot;
    private View menuShade, menuPanel;
    private volatile TelemetryFrame frame;
    private volatile long frameAt;
    private boolean connected;
    private int search;

    private FrameLayout body;
    private ImageView art;
    private TextView gameName;
    private TextView status;
    private DashView dash;
    private LinearLayout dataList;
    private final Map<String, int[]> dataPlaces = new java.util.HashMap<>();
    private final List<ChannelCard> dataCards = new ArrayList<>();
    private String dataShape = "";
    private String dataTab = "All";
    private TextView dataCount;
    private TextView gameChip, linkChip;
    private String artShown;
    private String lastGame;
    private String gameTitle = "";
    private int statusColour;
    private WifiManager.WifiLock wifi;
    private long lostAt;
    private boolean rediscovering;

    private final Runnable tick = new Runnable() {
        @Override public void run() {
            refresh();
            findPcAgain();
            main.postDelayed(this, 1000);
        }
    };

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        look = new Look(this, preferences().getString("theme", "dark"));
        // Open the way it was left, without asking again.
        String mode = preferences().getString("last_mode", "");
        String url = mode.equals("Wired") ? WIRED_URL : mode.equals("Wireless") ? preferences().getString("wireless_server", "") : "";
        if (url.isEmpty()) showChoice();
        else connect(url, mode);
        main.post(tick);
    }

    /** Turning the device redraws the screen and keeps the connection. */
    @Override public void onConfigurationChanged(Configuration configuration) {
        super.onConfigurationChanged(configuration);
        look = new Look(this, preferences().getString("theme", "dark"));
        if (screen == Screen.APP) showApp();
        else if (screen == Screen.CHOOSE) showChoice();
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) applyWindow();
    }

    /** Nothing is read or decoded while the app is out of sight. */
    @Override protected void onStart() {
        super.onStart();
        if (screen == Screen.APP && client == null) startClient();
    }

    @Override protected void onStop() {
        if (screen == Screen.APP) stopClient();
        super.onStop();
    }

    @Override protected void onDestroy() {
        stopClient();
        main.removeCallbacksAndMessages(null);
        super.onDestroy();
    }

    private SharedPreferences preferences() { return getPreferences(MODE_PRIVATE); }

    // ----- Window -----

    /** Awake and full screen while driving; the system bars stay elsewhere. */
    private void applyWindow() {
        boolean driving = screen == Screen.APP && page == Page.DRIVE;
        if (screen == Screen.APP && preferences().getBoolean("awake", true)) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        getWindow().setStatusBarColor(look.navigation);
        getWindow().setNavigationBarColor(look.navigation);
        WindowInsetsControllerCompat bars = WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        bars.setAppearanceLightStatusBars(look.light);
        bars.setAppearanceLightNavigationBars(look.light);
        bars.setSystemBarsBehavior(WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
        if (driving) bars.hide(WindowInsetsCompat.Type.systemBars());
        else bars.show(WindowInsetsCompat.Type.systemBars());
    }

    private void show(View root) {
        setContentView(root);
        ViewCompat.setOnApplyWindowInsetsListener(root, (view, insets) -> {
            Insets bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout() | WindowInsetsCompat.Type.ime());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return insets;
        });
        ViewCompat.requestApplyInsets(root);
        applyWindow();
    }

    // ----- Connecting -----

    private LinearLayout centredPage(LinearLayout column) {
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(look.canvas);
        LinearLayout holder = new LinearLayout(this);
        holder.setGravity(Gravity.CENTER);
        holder.setPadding(look.dp(24), look.dp(24), look.dp(24), look.dp(24));
        column.setOrientation(LinearLayout.VERTICAL);
        int width = Math.min(getResources().getDisplayMetrics().widthPixels - look.dp(48), look.dp(440));
        holder.addView(column, new LinearLayout.LayoutParams(width, -2));
        scroll.addView(holder, new ScrollView.LayoutParams(-1, -2));
        LinearLayout root = new LinearLayout(this);
        root.setBackgroundColor(look.canvas);
        root.addView(scroll, new LinearLayout.LayoutParams(-1, -1));
        return root;
    }

    private void heading(LinearLayout column, String title, String note) {
        ImageView logo = new ImageView(this);
        logo.setImageResource(R.mipmap.ic_launcher);
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(look.dp(92), look.dp(92));
        size.gravity = Gravity.CENTER_HORIZONTAL;
        column.addView(logo, size);
        TextView name = look.text(this, title, 26, look.text, look.heavy);
        name.setGravity(Gravity.CENTER);
        column.addView(name, gapAbove(16));
        TextView under = look.text(this, note, 14, look.muted, look.regular);
        under.setGravity(Gravity.CENTER);
        column.addView(under, gapAbove(8));
    }

    private LinearLayout.LayoutParams gapAbove(int gap) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-1, -2);
        params.topMargin = look.dp(gap);
        return params;
    }

    /** A large button with a title and a line saying what it does. */
    private LinearLayout choice(String title, String note, boolean primary, Runnable action) {
        LinearLayout button = new LinearLayout(this);
        button.setOrientation(LinearLayout.VERTICAL);
        button.setPadding(look.dp(18), look.dp(14), look.dp(18), look.dp(14));
        button.setBackground(look.pressable(primary ? look.accentDeep : look.surface, primary ? look.accent : look.stroke, 14));
        button.addView(look.text(this, title, 17, primary ? 0xffffffff : look.text, look.semi));
        if (!note.isEmpty()) button.addView(look.text(this, note, 12, primary ? 0xccffffff : look.muted, look.regular), gapAbove(3));
        button.setClickable(true);
        button.setFocusable(true);
        button.setOnClickListener(v -> action.run());
        return button;
    }

    private void showChoice() {
        screen = Screen.CHOOSE;
        search++;
        stopClient();
        LinearLayout column = new LinearLayout(this);
        heading(column, "KimDog Controller", "How does this device reach your PC?");
        column.addView(choice("USB Cable", "Quickest. Needs USB debugging turned on.", true, () -> connect(WIRED_URL, "Wired")), gapAbove(28));
        column.addView(choice("Wi-Fi", "Finds KimDog Controller on your network.", false, this::showSearch), gapAbove(12));
        show(centredPage(column));
    }

    private void showSearch() {
        screen = Screen.SEARCH;
        final int this_search = ++search;
        LinearLayout column = new LinearLayout(this);
        heading(column, "Finding Your PC", "Both need to be on the same Wi-Fi, with KimDog Controller open.");
        TextView result = look.text(this, "Searching…", 14, look.accent, look.semi);
        result.setGravity(Gravity.CENTER);
        column.addView(result, gapAbove(18));
        EditText address = new EditText(this);
        address.setSingleLine(true);
        address.setTextColor(look.text);
        address.setHintTextColor(look.muted);
        address.setHint("192.168.1.10:8765");
        address.setTypeface(look.regular);
        address.setTextSize(15);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setImeOptions(EditorInfo.IME_ACTION_GO);
        address.setPadding(look.dp(14), 0, look.dp(14), 0);
        address.setBackground(look.box(look.surface, look.stroke, 12));
        address.setText(preferences().getString("wireless_server", ""));
        LinearLayout.LayoutParams field = gapAbove(18);
        field.height = look.dp(52);
        column.addView(address, field);
        Runnable byHand = () -> {
            String value = address.getText().toString().trim();
            if (value.isEmpty()) { address.setError("Enter your PC's address"); return; }
            connect(value.startsWith("http") ? value : "http://" + value, "Wireless");
        };
        address.setOnEditorActionListener((v, action, event) -> { byHand.run(); return true; });
        column.addView(choice("Connect to This Address", "", true, byHand), gapAbove(10));
        column.addView(choice("Search Again", "", false, this::showSearch), gapAbove(10));
        column.addView(choice("Back", "", false, this::showChoice), gapAbove(10));
        show(centredPage(column));

        Thread worker = new Thread(() -> {
            String found = discover(preferences().getString("wireless_server", ""));
            android.util.Log.i("KimDog", "Search for the PC: " + (found == null ? "not found" : "found"));
            main.post(() -> {
                if (isFinishing() || screen != Screen.SEARCH || this_search != search) return;
                if (found != null) connect(found, "Wireless");
                else result.setText("Not found. Type the address shown on your PC, or search again.");
            });
        }, "kimdog-wifi-discovery");
        worker.setDaemon(true);
        worker.start();
    }

    /** Asks the network a few times over two seconds, as a single Wi-Fi broadcast is easily lost. */
    private static String discover(String known) {
        try (DatagramSocket socket = new DatagramSocket()) {
            socket.setBroadcast(true);
            socket.setSoTimeout(400);
            byte[] query = "KIMDOG_CONTROLLER_DISCOVER_V1".getBytes(StandardCharsets.UTF_8);
            List<InetAddress> targets = new ArrayList<>();
            targets.add(InetAddress.getByName("255.255.255.255"));
            for (NetworkInterface network : Collections.list(NetworkInterface.getNetworkInterfaces())) {
                for (InterfaceAddress address : network.getInterfaceAddresses())
                    if (address.getBroadcast() != null) targets.add(address.getBroadcast());
            }
            if (!known.isEmpty()) targets.add(InetAddress.getByName(Uri.parse(known).getHost()));
            for (int attempt = 0; attempt < 7; attempt++) {
                if (attempt == 2) targets.addAll(neighbours());
                int sent = 0;
                for (InetAddress target : targets) {
                    if (++sent % 16 == 0) Thread.sleep(5);
                    try { socket.send(new DatagramPacket(query, query.length, target, 8766)); }
                    catch (Exception unreachable) { if (attempt == 0) android.util.Log.w("KimDog", "Could not ask " + target + ": " + unreachable); }
                }
                try {
                    DatagramPacket packet = new DatagramPacket(new byte[96], 96);
                    socket.receive(packet);
                    String reply = new String(packet.getData(), packet.getOffset(), packet.getLength(), StandardCharsets.UTF_8);
                    if (reply.startsWith("KIMDOG_CONTROLLER_SERVER_V1:"))
                        return "http://" + packet.getAddress().getHostAddress() + ":" + reply.substring(reply.lastIndexOf(':') + 1);
                } catch (java.net.SocketTimeoutException quiet) { /* Ask again. */ }
            }
        } catch (Exception failed) { android.util.Log.w("KimDog", "Search for the PC failed", failed); }
        return null;
    }

    /** Every address on this device's own network, up to 254 of them. */
    private static List<InetAddress> neighbours() throws Exception {
        List<InetAddress> all = new ArrayList<>();
        for (NetworkInterface network : Collections.list(NetworkInterface.getNetworkInterfaces())) {
            if (!network.getName().startsWith("wlan") && !network.getName().startsWith("eth")) continue;
            for (InterfaceAddress address : network.getInterfaceAddresses()) {
                byte[] own = address.getAddress().getAddress();
                if (own.length != 4) continue;
                for (int host = 1; host < 255; host++) {
                    byte[] other = own.clone();
                    other[3] = (byte) host;
                    all.add(InetAddress.getByAddress(other));
                }
            }
        }
        return all;
    }

    private void connect(String url, String mode) {
        search++;
        String clean = url.trim();
        while (clean.endsWith("/")) clean = clean.substring(0, clean.length() - 1);
        SharedPreferences.Editor editor = preferences().edit().putString("last_mode", mode);
        if (mode.equals("Wireless")) editor.putString("wireless_server", clean);
        editor.apply();
        stopClient();
        serverUrl = clean;
        frame = null;
        frameAt = 0;
        accountName = "";
        accountEmail = "";
        accountPicture = null;
        page = Page.DRIVE;
        showApp();
        startClient();
        loadFromPc(serverUrl);
        loadAccount(serverUrl);
    }

    private boolean wired() { return serverUrl.equals(WIRED_URL); }

    private void startClient() {
        stopClient();
        lostAt = SystemClock.elapsedRealtime();
        client = new TelemetryClient(serverUrl, this);
        client.wantEverything(page == Page.DATA);
        client.start();
        if (wired()) return;
        // Stops Wi-Fi power saving from holding updates back while the dashboard is up.
        WifiManager manager = (WifiManager) getApplicationContext().getSystemService(WIFI_SERVICE);
        if (manager == null) return;
        wifi = manager.createWifiLock(Build.VERSION.SDK_INT >= 29 ? WifiManager.WIFI_MODE_FULL_LOW_LATENCY : WifiManager.WIFI_MODE_FULL_HIGH_PERF, "kimdog");
        wifi.acquire();
    }

    private void stopClient() {
        if (client != null) client.stop();
        client = null;
        connected = false;
        if (wifi != null && wifi.isHeld()) wifi.release();
        wifi = null;
    }

    /** A router can give the PC a new address; look for it rather than waiting on the old one. */
    private void findPcAgain() {
        if (screen != Screen.APP || client == null || connected || wired() || rediscovering) return;
        if (SystemClock.elapsedRealtime() - lostAt < 6000) return;
        rediscovering = true;
        final String old = serverUrl;
        Thread worker = new Thread(() -> {
            String found = discover(old);
            main.post(() -> {
                rediscovering = false;
                lostAt = SystemClock.elapsedRealtime();
                if (found == null || found.equals(old) || !old.equals(serverUrl) || client == null || connected) return;
                serverUrl = found;
                preferences().edit().putString("wireless_server", found).apply();
                startClient();
                loadFromPc(found);
                loadAccount(found);
            });
        }, "kimdog-wifi-again");
        worker.setDaemon(true);
        worker.start();
    }

    // ----- The app -----

    private void showApp() {
        screen = Screen.APP;
        appRoot = new FrameLayout(this);
        appRoot.setBackgroundColor(look.canvas);
        menuShade = null;
        menuPanel = null;

        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        gameName = null;
        gameChip = null;
        linkChip = null;
        art = null;
        if (page == Page.DRIVE) content.addView(driveHeader());
        else {
            content.addView(titleBar(page == Page.DATA ? "Telemetry" : "Settings"));
            View line = new View(this);
            line.setBackgroundColor(look.accentDeep);
            content.addView(line, new LinearLayout.LayoutParams(-1, look.dp(1)));
        }
        body = new FrameLayout(this);
        body.setPadding(look.dp(12), look.dp(4), look.dp(12), page == Page.DRIVE ? look.dp(12) : 0);
        content.addView(body, new LinearLayout.LayoutParams(-1, 0, 1));
        if (page != Page.DRIVE) content.addView(statusBar());

        appRoot.addView(content, new FrameLayout.LayoutParams(-1, -1));
        showPage();
        show(appRoot);
    }

    // ----- Sidebar -----

    private View menuButton() {
        ImageView button = new ImageView(this);
        button.setImageResource(R.drawable.ic_menu);
        button.setImageTintList(ColorStateList.valueOf(look.text));
        button.setPadding(look.dp(10), look.dp(10), look.dp(10), look.dp(10));
        button.setBackground(look.pressable(0, 0, 10));
        button.setContentDescription("Open menu");
        button.setClickable(true);
        button.setFocusable(true);
        button.setOnClickListener(v -> openMenu());
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(look.dp(44), look.dp(44));
        params.rightMargin = look.dp(8);
        button.setLayoutParams(params);
        return button;
    }

    private void openMenu() {
        if (menuPanel != null) return;
        menuShade = new View(this);
        menuShade.setBackgroundColor(0x99000000);
        menuShade.setOnClickListener(v -> closeMenu());
        appRoot.addView(menuShade, new FrameLayout.LayoutParams(-1, -1));
        int width = look.dp(290);
        menuPanel = menu();
        appRoot.addView(menuPanel, new FrameLayout.LayoutParams(width, -1));
        menuPanel.setTranslationX(-width);
        menuPanel.animate().translationX(0).setDuration(140).start();
        // Sign-in may have changed on the PC since it was last read.
        loadAccount(serverUrl);
    }

    private void closeMenu() {
        if (menuPanel == null) return;
        appRoot.removeView(menuPanel);
        appRoot.removeView(menuShade);
        menuPanel = null;
        menuShade = null;
    }

    @Override public void onBackPressed() {
        if (menuPanel != null) closeMenu();
        else super.onBackPressed();
    }

    private View menu() {
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setBackgroundColor(look.navigation);
        panel.setClickable(true);

        LinearLayout who = new LinearLayout(this);
        who.setGravity(Gravity.CENTER_VERTICAL);
        who.setPadding(look.dp(18), look.dp(20), look.dp(14), look.dp(18));
        FrameLayout ring = new FrameLayout(this);
        ring.setBackground(oval(0, look.accent));
        ring.setPadding(look.dp(2), look.dp(2), look.dp(2), look.dp(2));
        ImageView picture = new ImageView(this);
        picture.setScaleType(ImageView.ScaleType.CENTER_CROP);
        picture.setBackground(oval(look.raised, 0));
        picture.setClipToOutline(true);
        if (accountPicture != null) picture.setImageBitmap(accountPicture);
        else picture.setImageResource(R.mipmap.ic_launcher);
        ring.addView(picture, new FrameLayout.LayoutParams(-1, -1));
        who.addView(ring, new LinearLayout.LayoutParams(look.dp(66), look.dp(66)));
        LinearLayout words = new LinearLayout(this);
        words.setOrientation(LinearLayout.VERTICAL);
        words.addView(look.text(this, accountName.isEmpty() ? "Not Signed In" : accountName, 17, look.text, look.heavy));
        if (accountName.isEmpty()) words.addView(look.text(this, "Sign in on your PC and it shows here.", 11, look.muted, look.regular), gapAbove(3));
        else {
            if (!accountEmail.isEmpty()) words.addView(look.text(this, accountEmail, 12, look.muted, look.regular), gapAbove(2));
            TextView centre = look.text(this, "Account Center ↗", 12, look.accent, look.semi);
            centre.setPadding(0, look.dp(8), 0, look.dp(8));
            centre.setClickable(true);
            centre.setOnClickListener(v -> {
                try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("https://kimdog-logistics.com/account"))); }
                catch (Exception noBrowser) { /* Nothing can open links on this device. */ }
            });
            words.addView(centre);
        }
        LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(0, -2, 1);
        beside.leftMargin = look.dp(14);
        who.addView(words, beside);
        panel.addView(who);
        View line = new View(this);
        line.setBackgroundColor(look.stroke);
        panel.addView(line, new LinearLayout.LayoutParams(-1, look.dp(1)));

        navigationItem(panel, Page.DRIVE, "Drive", R.drawable.ic_drive);
        navigationItem(panel, Page.DATA, "Data", R.drawable.ic_data);
        navigationItem(panel, Page.SETTINGS, "Settings", R.drawable.ic_settings);
        return panel;
    }

    private android.graphics.drawable.GradientDrawable oval(int fill, int border) {
        android.graphics.drawable.GradientDrawable shape = new android.graphics.drawable.GradientDrawable();
        shape.setShape(android.graphics.drawable.GradientDrawable.OVAL);
        shape.setColor(fill);
        if (border != 0) shape.setStroke(look.dp(2), border);
        return shape;
    }

    /** As on the desktop's side bar: the current page is tinted and marked with a purple edge. */
    private void navigationItem(LinearLayout bar, Page target, String label, int icon) {
        boolean here = page == target;
        FrameLayout item = new FrameLayout(this);
        item.setBackground(look.pressable(here ? look.accentSoft : 0, 0, 0));
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(look.dp(22), 0, look.dp(16), 0);
        ImageView picture = new ImageView(this);
        picture.setImageResource(icon);
        picture.setImageTintList(ColorStateList.valueOf(here ? look.accent : look.muted));
        row.addView(picture, new LinearLayout.LayoutParams(look.dp(24), look.dp(24)));
        TextView name = look.text(this, label, 15, here ? look.text : look.muted, look.semi);
        LinearLayout.LayoutParams after = new LinearLayout.LayoutParams(-2, -2);
        after.leftMargin = look.dp(16);
        row.addView(name, after);
        item.addView(row, new FrameLayout.LayoutParams(-1, -1));
        if (here) {
            View edge = new View(this);
            edge.setBackgroundColor(look.accent);
            item.addView(edge, new FrameLayout.LayoutParams(look.dp(4), -1));
        }
        item.setClickable(true);
        item.setFocusable(true);
        item.setSelected(here);
        item.setContentDescription(label);
        item.setOnClickListener(v -> {
            if (page == target) { closeMenu(); return; }
            page = target;
            if (client != null) client.wantEverything(target == Page.DATA);
            showApp();
        });
        bar.addView(item, new LinearLayout.LayoutParams(-1, look.dp(58)));
    }

    private TextView statusPill() {
        TextView pill = look.text(this, "", 12, look.muted, look.semi);
        pill.setPadding(look.dp(11), look.dp(6), look.dp(11), look.dp(6));
        pill.setBackground(look.box(look.surface, look.stroke, 20));
        statusColour = 0;
        return pill;
    }

    private View driveHeader() {
        LinearLayout header = new LinearLayout(this);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setPadding(look.dp(10), look.dp(6), look.dp(14), look.dp(6));
        header.addView(menuButton());
        art = new ImageView(this);
        art.setScaleType(ImageView.ScaleType.CENTER_CROP);
        art.setBackground(look.box(look.surface, look.stroke, 9));
        art.setClipToOutline(true);
        header.addView(art, new LinearLayout.LayoutParams(look.dp(58), look.dp(36)));
        gameName = look.text(this, "", 16, look.text, look.heavy);
        gameName.setSingleLine(true);
        LinearLayout.LayoutParams name = new LinearLayout.LayoutParams(0, -2, 1);
        name.leftMargin = look.dp(10);
        header.addView(gameName, name);
        status = statusPill();
        header.addView(status);
        artShown = null;
        return header;
    }

    /** The desktop app's title bar: mark, name, the page you are on. */
    private View titleBar(String pageName) {
        LinearLayout bar = new LinearLayout(this);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setPadding(look.dp(10), look.dp(6), look.dp(14), look.dp(6));
        bar.setBackgroundColor(look.navigation);
        bar.addView(menuButton());
        ImageView mark = new ImageView(this);
        mark.setImageResource(R.mipmap.ic_launcher);
        bar.addView(mark, new LinearLayout.LayoutParams(look.dp(34), look.dp(34)));
        LinearLayout name = new LinearLayout(this);
        name.setOrientation(LinearLayout.VERTICAL);
        TextView first = look.text(this, "KIMDOG", 14, look.text, look.heavy);
        first.setLetterSpacing(0.08f);
        first.setIncludeFontPadding(false);
        name.addView(first);
        TextView second = look.text(this, "CONTROLLER", 8, look.accent, look.semi);
        second.setLetterSpacing(0.28f);
        second.setIncludeFontPadding(false);
        name.addView(second, gapAbove(2));
        LinearLayout.LayoutParams lockup = new LinearLayout.LayoutParams(-2, -2);
        lockup.leftMargin = look.dp(10);
        bar.addView(name, lockup);
        View divider = new View(this);
        divider.setBackgroundColor(look.stroke);
        LinearLayout.LayoutParams line = new LinearLayout.LayoutParams(look.dp(1), look.dp(22));
        line.setMargins(look.dp(16), 0, look.dp(14), 0);
        bar.addView(divider, line);
        bar.addView(look.text(this, pageName, 15, look.text, look.semi), new LinearLayout.LayoutParams(0, -2, 1));
        status = statusPill();
        bar.addView(status);
        return bar;
    }

    /** The chips along the bottom of the desktop app. */
    private View statusBar() {
        LinearLayout bar = new LinearLayout(this);
        bar.setPadding(look.dp(12), look.dp(7), look.dp(12), look.dp(7));
        bar.setBackgroundColor(look.navigation);
        linkChip = chip(bar, "CONNECTION");
        gameChip = chip(bar, "GAME");
        return bar;
    }

    private TextView chip(LinearLayout bar, String label) {
        LinearLayout chip = new LinearLayout(this);
        chip.setOrientation(LinearLayout.VERTICAL);
        chip.setPadding(look.dp(12), look.dp(5), look.dp(14), look.dp(5));
        chip.setBackground(look.box(look.surface, look.stroke, 9));
        TextView over = look.text(this, label, 8, look.muted, look.semi);
        over.setLetterSpacing(0.15f);
        chip.addView(over);
        TextView value = look.text(this, "", 12, look.text, look.mono);
        value.setSingleLine(true);
        chip.addView(value);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-2, -2);
        params.rightMargin = look.dp(8);
        bar.addView(chip, params);
        return value;
    }

    private void showPage() {
        body.removeAllViews();
        dash = null;
        dataList = null;
        dataCount = null;
        dataPlaces.clear();
        dataCards.clear();
        dataShape = "";
        if (page == Page.DRIVE) {
            dash = new DashView(this, look);
            body.addView(dash, new FrameLayout.LayoutParams(-1, -1));
        } else {
            ScrollView scroll = new ScrollView(this);
            scroll.setVerticalScrollBarEnabled(false);
            LinearLayout list = new LinearLayout(this);
            list.setOrientation(LinearLayout.VERTICAL);
            list.setPadding(0, look.dp(8), 0, look.dp(12));
            scroll.addView(list);
            body.addView(scroll, new FrameLayout.LayoutParams(-1, -1));
            // Cards scrolled into view fill at once, even if the game is paused.
            scroll.setOnScrollChangeListener((view, x, y, oldX, oldY) -> refresh());
            if (page == Page.DATA) dataList = list;
            else settings(list);
        }
        refresh();
    }

    // ----- Live values -----

    private boolean fresh() {
        return connected && frameAt > 0 && SystemClock.elapsedRealtime() - frameAt < STALE_AFTER_MS;
    }

    private void refresh() {
        if (screen != Screen.APP || status == null) return;
        TelemetryFrame now = frame;
        boolean live = now != null && now.feedConnected && connected;
        String raw = now == null ? "" : now.game;
        if (!raw.equals(lastGame)) {
            lastGame = raw;
            gameTitle = raw.trim().isEmpty() ? "" : pretty(raw);
        }

        String state;
        int colour;
        if (!connected) {
            state = "Looking for PC…";
            colour = look.warning;
        } else if (live && fresh()) {
            state = "● Live";
            colour = look.live;
        } else if (live) {
            state = "No data for " + (SystemClock.elapsedRealtime() - frameAt) / 1000 + " s";
            colour = look.warning;
        } else {
            state = gameTitle.isEmpty() ? "PC connected" : "Waiting for data";
            colour = look.muted;
        }
        set(status, state);
        // Setting a colour redraws the text even when it is the same colour.
        if (colour != statusColour) status.setTextColor(statusColour = colour);
        if (gameName != null) set(gameName, gameTitle.isEmpty() ? "No Game Running" : gameTitle);
        if (gameChip != null) set(gameChip, gameTitle.isEmpty() ? "Not Running" : gameTitle);
        if (linkChip != null) set(linkChip, !connected ? "Not Connected" : wired() ? "USB Cable" : "Wi-Fi");
        showArt(raw);
        if (dash != null) dash.show(now, live && fresh(), speedUnit());
        if (dataList != null) showData(now);
    }

    private String speedUnit() {
        String saved = preferences().getString("units", "");
        if (saved.equals("imperial")) return "mph";
        if (saved.equals("metric")) return "km/h";
        String country = Locale.getDefault().getCountry();
        return country.equals("GB") || country.equals("US") ? "mph" : "km/h";
    }

    // ----- Data -----

    private static final String[] GROUPS = {"Timing", "Tyres & Suspension", "Engine & Fuel", "Motion", "Car & Game"};
    private static final int CARD_ROWS = 24;

    private static String groupOf(String name) {
        String n = name.toLowerCase(Locale.ROOT);
        if (n.matches(".*(tyre|tire|wheel|brake|suspension|slip|ride).*")) return GROUPS[1];
        if (n.matches(".*(lap|time|sector|position|flag|stage|race|split|delta).*")) return GROUPS[0];
        if (n.matches(".*(engine|fuel|water|oil|turbo|boost|rpm|temp|gear|battery|ers|drs).*")) return GROUPS[2];
        if (n.matches(".*(veloc|accel|speed|yaw|pitch|roll|angle|heading|force|g_|aero).*")) return GROUPS[3];
        return GROUPS[4];
    }

    private void showData(TelemetryFrame now) {
        // Only cards on screen are worked on, so hundreds of channels cost no more than a screenful.
        List<Object[]> rows = new ArrayList<>();
        if (now != null) {
            NumberFormat format = NumberFormat.getNumberInstance(Locale.getDefault());
            format.setMaximumFractionDigits(2);
            // Measured channels always show two places, so their digits hold still.
            NumberFormat steady = NumberFormat.getNumberInstance(Locale.getDefault());
            steady.setMinimumFractionDigits(2);
            steady.setMaximumFractionDigits(2);
            // Each row is {key, name, value, how to write it, unit}.
            for (Map.Entry<String, Double> entry : now.extra.entrySet()) rows.add(new Object[]{"e" + entry.getKey(), entry.getKey(), entry.getValue(), format, ""});
            for (TelemetryFrame.Channel channel : now.nativeChannels)
                rows.add(new Object[]{"n" + channel.id, channel.label, channel.value, steady, channel.unit});
            for (Map.Entry<String, String> entry : now.metadata.entrySet()) rows.add(new Object[]{"m" + entry.getKey(), entry.getKey(), entry.getValue(), null, ""});
        }
        StringBuilder shape = new StringBuilder(dataTab);
        for (Object[] row : rows) shape.append('|').append(row[0]);
        if (!shape.toString().equals(dataShape)) {
            dataShape = shape.toString();
            buildData(rows);
        }
        boolean[] changed = new boolean[dataCards.size()], seen = new boolean[dataCards.size()];
        android.graphics.Rect area = new android.graphics.Rect();
        for (int i = 0; i < seen.length; i++) seen[i] = dataCards.get(i).getHeight() == 0 || dataCards.get(i).getGlobalVisibleRect(area);
        for (Object[] row : rows) {
            int[] place = dataPlaces.get((String) row[0]);
            if (place == null || !seen[place[0]]) continue;
            String text = row[3] == null ? (String) row[2] : ((NumberFormat) row[3]).format(row[2]);
            String unit = (String) row[4];
            changed[place[0]] |= dataCards.get(place[0]).set(place[1], unit.isEmpty() ? text : text + " " + unit);
        }
        for (int i = 0; i < changed.length; i++) if (changed[i]) dataCards.get(i).invalidate();
    }

    private void buildData(List<Object[]> rows) {
        dataList.removeAllViews();
        dataPlaces.clear();
        dataCards.clear();
        if (rows.isEmpty()) {
            LinearLayout empty = card(dataList, "Telemetry", "Everything your game sends shows here once you are driving.");
            empty.setGravity(Gravity.CENTER_HORIZONTAL);
            return;
        }
        Map<String, List<String[]>> groups = new LinkedHashMap<>();
        for (String group : GROUPS) groups.put(group, new ArrayList<>());
        for (Object[] row : rows) {
            // Game channels come with their own label; the others are only ids.
            String key = (String) row[0], name = key.startsWith("n") ? (String) row[1] : pretty((String) row[1]);
            groups.get(groupOf(name)).add(new String[]{key, name});
        }
        if (!dataTab.equals("All") && groups.get(dataTab).isEmpty()) dataTab = "All";

        List<String> tabs = new ArrayList<>();
        tabs.add("All");
        for (Map.Entry<String, List<String[]>> group : groups.entrySet()) if (!group.getValue().isEmpty()) tabs.add(group.getKey());
        android.widget.HorizontalScrollView across = new android.widget.HorizontalScrollView(this);
        across.setHorizontalScrollBarEnabled(false);
        across.addView(pills(tabs.toArray(new String[0]), tabs.indexOf(dataTab), 40, picked -> {
            dataTab = tabs.get(picked);
            dataShape = "";
            refresh();
        }));
        dataList.addView(across);
        dataCount = look.text(this, rows.size() + " channels from your game", 12, look.muted, look.regular);
        dataList.addView(dataCount, gapAbove(8));

        int columns = Math.max(1, Math.min(4, (getResources().getConfiguration().screenWidthDp - 30) / 260));
        LinearLayout line = new LinearLayout(this);
        line.setBaselineAligned(false);
        LinearLayout[] column = new LinearLayout[columns];
        int[] height = new int[columns];
        for (int i = 0; i < columns; i++) {
            column[i] = new LinearLayout(this);
            column[i].setOrientation(LinearLayout.VERTICAL);
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, -2, 1);
            params.leftMargin = i == 0 ? 0 : look.dp(10);
            line.addView(column[i], params);
        }
        dataList.addView(line, gapAbove(2));

        for (Map.Entry<String, List<String[]>> group : groups.entrySet()) {
            if (!dataTab.equals("All") && !dataTab.equals(group.getKey())) continue;
            List<String[]> all = group.getValue();
            // Long groups are split so they can sit side by side.
            for (int from = 0; from < all.size(); from += CARD_ROWS) {
                List<String[]> part = all.subList(from, Math.min(all.size(), from + CARD_ROWS));
                String[] names = new String[part.size()];
                for (int i = 0; i < names.length; i++) {
                    names[i] = part.get(i)[1];
                    dataPlaces.put(part.get(i)[0], new int[]{dataCards.size(), i});
                }
                ChannelCard card = new ChannelCard(this, look, from == 0 ? group.getKey() : group.getKey() + " (continued)", names);
                dataCards.add(card);
                int shortest = 0;
                for (int i = 1; i < columns; i++) if (height[i] < height[shortest]) shortest = i;
                height[shortest] += card.rows() + 2;
                column[shortest].addView(card, gapAbove(8));
            }
        }
    }

    // ----- Settings -----

    private void settings(LinearLayout list) {
        boolean two = getResources().getConfiguration().screenWidthDp >= 700;
        LinearLayout line = new LinearLayout(this);
        line.setOrientation(two ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        line.setBaselineAligned(false);
        LinearLayout first = new LinearLayout(this), second = new LinearLayout(this);
        first.setOrientation(LinearLayout.VERTICAL);
        second.setOrientation(LinearLayout.VERTICAL);
        line.addView(first, two ? new LinearLayout.LayoutParams(0, -2, 1) : new LinearLayout.LayoutParams(-1, -2));
        LinearLayout.LayoutParams beside = two ? new LinearLayout.LayoutParams(0, -2, 1) : new LinearLayout.LayoutParams(-1, -2);
        if (two) beside.leftMargin = look.dp(10);
        line.addView(second, beside);
        list.addView(line);

        LinearLayout display = card(first, "Display", "How the dashboard looks and reads.");
        option(display, "Speed", pills(new String[]{"mph", "km/h"}, speedUnit().equals("mph") ? 0 : 1, 36, picked -> {
            preferences().edit().putString("units", picked == 0 ? "imperial" : "metric").apply();
            showApp();
        }));
        String theme = preferences().getString("theme", "dark");
        option(display, "Theme", pills(new String[]{"Dark", "Light", "Device"}, theme.equals("light") ? 1 : theme.equals("system") ? 2 : 0, 36, picked -> {
            preferences().edit().putString("theme", picked == 1 ? "light" : picked == 2 ? "system" : "dark").apply();
            look = new Look(this, preferences().getString("theme", "dark"));
            showApp();
        }));
        Switch awake = new Switch(this);
        awake.setChecked(preferences().getBoolean("awake", true));
        awake.setThumbTintList(ColorStateList.valueOf(0xffffffff));
        awake.setTrackTintList(new ColorStateList(new int[][]{{android.R.attr.state_checked}, {}}, new int[]{look.accent, look.muted}));
        awake.setOnCheckedChangeListener((button, on) -> {
            preferences().edit().putBoolean("awake", on).apply();
            applyWindow();
        });
        option(display, "Keep Screen Awake", awake);

        LinearLayout pc = card(second, "Your PC", wired() ? "Connected by USB cable." : "Connected over Wi-Fi.");
        if (!wired()) option(pc, "Address", look.text(this, serverUrl.replace("http://", ""), 13, look.text, look.mono));
        if (!accountName.isEmpty()) option(pc, "KimDog Account", look.text(this, accountName, 13, look.text, look.semi));
        option(pc, "Connection", pills(new String[]{"Change"}, -1, 36, picked -> {
            preferences().edit().remove("last_mode").apply();
            showChoice();
        }));
        LinearLayout about = card(second, "About", "KimDog Controller for Android.");
        option(about, "Version", look.text(this, version(), 13, look.text, look.mono));
    }

    private String version() {
        try { return getPackageManager().getPackageInfo(getPackageName(), 0).versionName; }
        catch (Exception unknown) { return ""; }
    }

    /** A desktop-style card: heading, a line about it, then a divider. */
    private LinearLayout card(LinearLayout parent, String title, String note) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(look.dp(16), look.dp(14), look.dp(16), look.dp(8));
        card.setBackground(look.box(look.surface, 0, 8));
        card.addView(look.text(this, title, 15, look.text, look.heavy));
        card.addView(look.text(this, note, 12, look.muted, look.regular), gapAbove(3));
        divider(card, 12);
        parent.addView(card, gapAbove(8));
        return card;
    }

    private void divider(LinearLayout card, int gap) {
        View line = new View(this);
        line.setBackgroundColor(look.stroke);
        LinearLayout.LayoutParams params = gapAbove(gap);
        params.height = look.dp(1);
        card.addView(line, params);
    }

    /** A setting: its name on the left, its control on the right. */
    private void option(LinearLayout card, String name, View control) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(look.dp(56));
        row.addView(look.text(this, name, 14, look.text, look.regular), new LinearLayout.LayoutParams(0, -2, 1));
        row.addView(control, new LinearLayout.LayoutParams(-2, -2));
        card.addView(row);
    }

    private interface Pick { void picked(int index); }

    /** The desktop's outlined buttons; the chosen one is ringed in purple. */
    private LinearLayout pills(String[] labels, int chosen, int tall, Pick pick) {
        LinearLayout row = new LinearLayout(this);
        for (int i = 0; i < labels.length; i++) {
            final int index = i;
            boolean on = i == chosen;
            TextView option = look.text(this, labels[i], 13, on ? look.accent : look.text, look.semi);
            option.setGravity(Gravity.CENTER);
            option.setMinWidth(look.dp(62));
            option.setPadding(look.dp(14), 0, look.dp(14), 0);
            option.setBackground(look.pressable(on ? look.accentSoft : look.raised, on ? look.accent : look.stroke, 9));
            option.setClickable(true);
            option.setFocusable(true);
            option.setSelected(on);
            option.setOnClickListener(v -> pick.picked(index));
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-2, look.dp(tall));
            params.leftMargin = i == 0 ? 0 : look.dp(6);
            row.addView(option, params);
        }
        return row;
    }

    // ----- From the PC -----

    private static byte[] read(String url) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setConnectTimeout(4000);
        connection.setReadTimeout(6000);
        try (InputStream input = connection.getInputStream(); ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[4096];
            int count;
            while ((count = input.read(buffer)) >= 0) output.write(buffer, 0, count);
            return output.toByteArray();
        } finally {
            connection.disconnect();
        }
    }

    /** The list of game pictures, and whose account the PC is signed in to. Neither is needed to drive. */
    private void loadFromPc(String base) {
        Thread worker = new Thread(() -> {
            try {
                JSONObject list = new JSONObject(new String(read(base + "/game-artwork.json"), StandardCharsets.UTF_8));
                java.util.Iterator<String> names = list.keys();
                while (names.hasNext()) {
                    String name = names.next();
                    JSONObject entry = list.optJSONObject(name);
                    String source = entry == null ? "" : entry.optString("source", "");
                    if (!source.isEmpty()) artworkUrls.put(normalise(name), source);
                }
                main.post(() -> { artShown = null; refresh(); });
            } catch (Exception unavailable) { /* The app's own mark stands in. */ }
        }, "kimdog-pc-details");
        worker.setDaemon(true);
        worker.start();
    }

    /** Whoever the PC app is signed in as, so there is nothing to sign in to here. */
    private void loadAccount(String base) {
        Thread worker = new Thread(() -> {
            try {
                String body = new String(read(base + "/api/account/profile"), StandardCharsets.UTF_8);
                JSONObject profile = body.startsWith("{") ? new JSONObject(body) : new JSONObject();
                String name = profile.optString("name", ""), email = profile.optString("emailHint", "");
                String data = profile.optString("picture", "");
                Bitmap picture = null;
                if (data.startsWith("data:") && data.indexOf(',') > 0) {
                    byte[] bytes = Base64.decode(data.substring(data.indexOf(',') + 1), Base64.DEFAULT);
                    picture = smallBitmap(bytes, look.dp(66));
                }
                final Bitmap decoded = picture;
                main.post(() -> {
                    if (!base.equals(serverUrl)) return;
                    boolean changed = !name.equals(accountName) || !email.equals(accountEmail) || (decoded == null) != (accountPicture == null);
                    accountName = name;
                    accountEmail = email;
                    accountPicture = decoded;
                    if (changed && menuPanel != null) {
                        closeMenu();
                        openMenu();
                        menuPanel.animate().cancel();
                        menuPanel.setTranslationX(0);
                    }
                });
            } catch (Exception unavailable) { /* Signed out, or an older PC app. */ }
        }, "kimdog-account");
        worker.setDaemon(true);
        worker.start();
    }

    /** Decoded no bigger than about twice what is shown. */
    private static Bitmap smallBitmap(byte[] bytes, int wide) {
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        options.inSampleSize = 1;
        while (options.outWidth / (options.inSampleSize * 2) >= wide) options.inSampleSize *= 2;
        options.inJustDecodeBounds = false;
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
    }

    private void showArt(String game) {
        if (art == null) return;
        String key = normalise(game);
        if (key.equals(artShown)) return;
        artShown = key;
        Bitmap cached = artworkCache.get(key);
        if (cached != null) { art.setImageBitmap(cached); return; }
        art.setImageResource(R.mipmap.ic_launcher);
        if (key.isEmpty()) return;
        String source = artworkUrls.get(key);
        if (source == null) {
            for (Map.Entry<String, String> item : artworkUrls.entrySet()) {
                if (key.contains(item.getKey()) || item.getKey().contains(key)) { source = item.getValue(); break; }
            }
        }
        if (source == null) return;
        final String url = source;
        Thread worker = new Thread(() -> {
            try {
                byte[] bytes = read(url);
                // Store covers are far larger than the header needs; decode a small copy.
                Bitmap picture = smallBitmap(bytes, look.dp(120));
                if (picture == null) return;
                artworkCache.put(key, picture);
                main.post(() -> { if (key.equals(artShown) && art != null) art.setImageBitmap(picture); });
            } catch (Exception offline) { /* The app's own mark stands in. */ }
        }, "kimdog-game-art");
        worker.setDaemon(true);
        worker.start();
    }

    // ----- Telemetry -----

    @Override public void onFrame(TelemetryFrame next) {
        frame = next;
        frameAt = SystemClock.elapsedRealtime();
        // Draw it at once; if more arrive before that happens, only the newest is drawn.
        if (renderPosted.compareAndSet(false, true)) main.post(() -> { renderPosted.set(false); refresh(); });
    }

    @Override public void onConnectionState(boolean now) {
        final TelemetryClient from = client;
        main.post(() -> {
            if (from != client) return;
            if (connected && !now) lostAt = SystemClock.elapsedRealtime();
            connected = now;
            refresh();
        });
    }

    private static void set(TextView view, String value) {
        if (!value.contentEquals(view.getText())) view.setText(value);
    }

    private static String normalise(String value) { return value.toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9]", ""); }

    private static String words(String id) { return id.replace('_', ' ').replace('-', ' '); }

    private static String pretty(String id) {
        StringBuilder out = new StringBuilder();
        for (String word : words(id).split(" ")) {
            if (word.isEmpty()) continue;
            if (out.length() > 0) out.append(' ');
            // Wheel positions read as FL, FR, RL, RR.
            if (word.matches("fl|fr|rl|rr")) out.append(word.toUpperCase(Locale.ROOT));
            else out.append(Character.toUpperCase(word.charAt(0))).append(word.substring(1));
        }
        return out.toString();
    }
}
