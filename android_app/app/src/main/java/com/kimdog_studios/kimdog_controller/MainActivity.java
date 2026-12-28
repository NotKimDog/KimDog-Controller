package com.kimdog_studios.kimdog_controller;

import android.app.Activity;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Bitmap;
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

import org.json.JSONArray;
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
    static final String WIRED_URL = "http://127.0.0.1:8765";
    /** The PC sends at least this often while it is there; longer than this and the numbers are old. */
    private static final long STALE_AFTER_MS = 6000;

    private enum Screen { CHOOSE, SEARCH, SETUP, BOOT, APP }
    private enum Page { DRIVE, DATA, GAMES, RIG, SETTINGS }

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
    private boolean loadingLook;
    private ScrollView settingsScroll;

    private FrameLayout body;
    private ImageView art;
    private TextView gameName;
    private TextView status;
    private DashView dash;
    private RigPage rig;
    private SetupWizard wizard;
    private BootScreen boot;
    private GamesPage gamesPage;
    /** Two at a time, so a long list of games does not open a connection for each at once. */
    private final java.util.concurrent.ExecutorService artLoader = java.util.concurrent.Executors.newFixedThreadPool(2);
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
    private BoardView board;
    /** Whether the PC last said a game was running, kept across a lost connection. */
    private boolean gameOn;
    private int statusColour;
    private WifiManager.WifiLock wifi;
    private long lostAt;
    private boolean rediscovering;
    private boolean probingCable;
    private long probedAt;

    private final Runnable tick = new Runnable() {
        @Override public void run() {
            refresh();
            dimWhenIdle();
            if (screen == Screen.APP && client != null) loadAppearance(serverUrl);
            preferCable();
            findPcAgain();
            main.postDelayed(this, 1000);
        }
    };

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        look = Look.from(this, preferences());
        if (!preferences().getBoolean("setup_done", false)) {
            showSetup();
            main.post(tick);
            return;
        }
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
        look = Look.from(this, preferences());
        if (screen == Screen.APP) showApp();
        else if (screen == Screen.CHOOSE) showChoice();
        else if (screen == Screen.SETUP) wizard.show();
        else if (screen == Screen.BOOT) boot.show();
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) applyWindow();
    }

    /** Nothing is read or decoded while the app is out of sight. */
    @Override protected void onStart() {
        super.onStart();
        if (screen == Screen.APP && client == null) {
            startClient();
            if (page == Page.RIG || page == Page.GAMES) showApp();
        }
    }

    @Override protected void onStop() {
        if (screen == Screen.APP) {
            stopClient();
            closeRig();
        }
        super.onStop();
    }

    @Override protected void onDestroy() {
        stopClient();
        if (boot != null) boot.stop();
        main.removeCallbacksAndMessages(null);
        super.onDestroy();
    }

    private SharedPreferences preferences() { return getPreferences(MODE_PRIVATE); }

    // ----- Window -----

    /** Awake and full screen while driving; the system bars stay elsewhere. */
    private void applyWindow() {
        boolean driving = screen == Screen.APP && page == Page.DRIVE;
        String direction = preferences().getString("direction", "auto");
        int wanted = direction.equals("landscape") ? android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                : direction.equals("portrait") ? android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
                : android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED;
        if (getRequestedOrientation() != wanted) setRequestedOrientation(wanted);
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
        closeRig();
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
    static String discover(String known) {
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
        page = startPage();
        showBoot();
    }

    // ----- Starting -----

    private void showSetup() {
        screen = Screen.SETUP;
        search++;
        stopClient();
        closeRig();
        wizard = new SetupWizard(this, preferences(), new SetupWizard.Host() {
            @Override public Look look() { return look; }
            @Override public void present(View view) { show(view); }
            @Override public void restyle() { look = Look.from(MainActivity.this, preferences()); }
            @Override public void finished(String url, String mode) { connect(url, mode); }
        });
        wizard.show();
    }

    private void showBoot() {
        screen = Screen.BOOT;
        if (boot != null) boot.stop();
        boot = new BootScreen(this, preferences(), new BootScreen.Host() {
            @Override public Look look() { return look; }
            @Override public void present(View view) { show(view); }
            @Override public void restyle() { look = Look.from(MainActivity.this, preferences()); }
            @Override public void account(String name, String email, Bitmap picture) {
                accountName = name;
                accountEmail = email;
                accountPicture = picture;
            }
            @Override public void artworkList(String json) { readArtworkList(json); }
            @Override public void warmCover(String game) { cover(normalise(game)); }
            @Override public void enter(String url) {
                serverUrl = url;
                showApp();
                startClient();
                if (artworkUrls.isEmpty()) loadFromPc(url);
            }
            @Override public void changeConnection() { showChoice(); }
        }, serverUrl);
        boot.start();
    }

    private boolean wired() { return serverUrl.equals(WIRED_URL); }

    private void startClient() {
        stopClient();
        lostAt = SystemClock.elapsedRealtime();
        client = new TelemetryClient(serverUrl, this);
        client.wantEverything(everything());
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

    /**
     * The cable delivers every update on time, where Wi-Fi can hold them back for a tenth of a second
     * or more. So it is used whenever it is there, and Wi-Fi again once it is unplugged.
     */
    private void preferCable() {
        if (screen != Screen.APP || client == null || !preferences().getString("last_mode", "").equals("Wireless")) return;
        long now = SystemClock.elapsedRealtime();
        if (wired()) {
            String wireless = preferences().getString("wireless_server", "");
            if (!connected && now - lostAt > 1500 && !wireless.isEmpty()) switchTo(wireless);
            return;
        }
        if (probingCable || now - probedAt < 3000) return;
        probingCable = true;
        probedAt = now;
        Thread worker = new Thread(() -> {
            boolean there = false;
            try {
                HttpURLConnection probe = (HttpURLConnection) new URL(WIRED_URL + "/api/telemetry").openConnection();
                probe.setConnectTimeout(400);
                probe.setReadTimeout(800);
                there = probe.getResponseCode() == HttpURLConnection.HTTP_OK;
                probe.disconnect();
            } catch (Exception unplugged) { /* No cable, or no PC app at the other end. */ }
            final boolean found = there;
            main.post(() -> {
                probingCable = false;
                if (found && screen == Screen.APP && client != null && !wired()) switchTo(WIRED_URL);
            });
        }, "kimdog-cable");
        worker.setDaemon(true);
        worker.start();
    }

    private void switchTo(String url) {
        serverUrl = url;
        startClient();
        refresh();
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
        units = Units.from(preferences());
        if (client != null) client.wantEverything(everything());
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
            content.addView(titleBar(page == Page.DATA ? "Telemetry" : page == Page.GAMES ? "Games" : page == Page.RIG ? "Rig" : "Settings"));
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
        if (screen == Screen.SETUP && wizard.back()) return;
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
        navigationItem(panel, Page.GAMES, "Games", R.drawable.ic_games);
        navigationItem(panel, Page.RIG, "Rig", R.drawable.ic_rig);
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
            if (client != null) preferences().edit().putString("last_page", target.name()).apply();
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
        // A phone held upright has no room for the picture and the name both.
        if (getResources().getConfiguration().screenWidthDp < 600) art.setVisibility(View.GONE);
        gameName = look.text(this, "", 16, look.text, look.heavy);
        gameName.setSingleLine(true);
        gameName.setEllipsize(android.text.TextUtils.TruncateAt.END);
        LinearLayout.LayoutParams name = new LinearLayout.LayoutParams(0, -2, 1);
        name.leftMargin = look.dp(10);
        header.addView(gameName, name);
        header.addView(layoutPicker());
        status = statusPill();
        header.addView(status);
        artShown = null;
        return header;
    }

    private static final String[] CAR_LAYOUTS = {"Race", "Tyres", "Timing", "Engine", "Map", "Strategy", "Custom", "Buttons"};
    /** A truck has no laps and no tyre readings, so it has a screen of its own in their place. */
    private static final String[] TRUCK_LAYOUTS = {"Race", "Truck", "Engine", "Map", "Custom", "Buttons"};
    /** Whether the layouts on offer are a truck's. */
    private boolean trucking;

    private static boolean isTruck(String game) { return game.contains("Truck Simulator"); }

    /** The built-in layouts, with any drawn on the PC before the button box. */
    private String[] layouts() {
        List<String> all = new ArrayList<>(java.util.Arrays.asList(trucking ? TRUCK_LAYOUTS : CAR_LAYOUTS));
        JSONArray boards = boards();
        for (int i = 0; i < boards.length(); i++) {
            JSONObject board = boards.optJSONObject(i);
            if (board != null) all.add(all.size() - 1, board.optString("name"));
        }
        return all.toArray(new String[0]);
    }

    private JSONArray boards() {
        try { return new JSONArray(preferences().getString("pc_boards", "[]")); }
        catch (org.json.JSONException damaged) { return new JSONArray(); }
    }

    /** The tiles of a dashboard drawn on the PC, or null if the name is a built-in layout. */
    private JSONArray designed(String name) {
        JSONArray boards = boards();
        for (int i = 0; i < boards.length(); i++) {
            JSONObject board = boards.optJSONObject(i);
            if (board != null && board.optString("name").equals(name)) return board.optJSONArray("tiles");
        }
        return null;
    }

    private int layout() {
        String saved = preferences().getString("layout", "Race");
        if (trucking && (saved.equals("Tyres") || saved.equals("Timing"))) saved = "Truck";
        return indexOf(layouts(), saved);
    }

    private String layoutName() { return layouts()[layout()]; }

    /** Whether the screen in view needs everything the game sends, not only the driving figures. */
    private boolean everything() { return page == Page.DATA || (page == Page.DRIVE && !layoutName().equals("Race") && !layoutName().equals("Buttons")); }

    private void chooseLayout(int wanted) {
        preferences().edit().putString("layout", layouts()[Math.floorMod(wanted, layouts().length)]).apply();
        showApp();
    }

    /** Every layout by name where there is room, or one button that steps through them. */
    private View layoutPicker() {
        String[] all = layouts();
        // Every name fits side by side on a wide screen with few of them; otherwise they are listed.
        View picker = getResources().getConfiguration().screenWidthDp >= 900 && all.length <= 9
                ? pills(all, layout(), 36, picked -> chooseLayout(picked))
                : pills(new String[]{layoutName() + " \u25be"}, -1, 36, picked ->
                        new android.app.AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                                .setTitle("Drive Layout")
                                .setItems(all, (dialog, which) -> chooseLayout(which))
                                .show());
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(-2, -2);
        size.rightMargin = look.dp(10);
        picker.setLayoutParams(size);
        return picker;
    }

    private float swipeFrom;

    /** A swipe across the Drive screen moves to the next layout, or back. */
    private void swipeable(View view) {
        view.setOnTouchListener((touched, event) -> {
            if (event.getActionMasked() == android.view.MotionEvent.ACTION_DOWN) swipeFrom = event.getRawX();
            else if (event.getActionMasked() == android.view.MotionEvent.ACTION_UP) {
                float moved = event.getRawX() - swipeFrom;
                if (Math.abs(moved) > look.dp(120)) {
                    chooseLayout(layout() + (moved < 0 ? 1 : -1));
                    return true;
                }
            }
            // The custom layout also takes taps of its own.
            touched.onTouchEvent(event);
            return true;
        });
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
        closeRig();
        dash = null;
        board = null;
        warning = null;
        flag = null;
        dataList = null;
        dataCount = null;
        dataPlaces.clear();
        dataCards.clear();
        dataShape = "";
        settingsScroll = null;
        if (page == Page.DRIVE) {
            double shift = preferences().getInt("shift_at", 95) / 100.0;
            View drive;
            warning = null;
            if (layoutName().equals("Buttons")) {
                // Buttons are touched, not read in a windscreen, and a swipe would press them.
                body.addView(new ButtonBox(this, look, preferences(), this::pressButton), new FrameLayout.LayoutParams(-1, -1));
            } else {
                if (layoutName().equals("Race")) drive = dash = new DashView(this, look, shift);
                else drive = board = new BoardView(this, look, layoutName(), shift, preferences(), designed(layoutName()));
                body.addView(drive, new FrameLayout.LayoutParams(-1, -1));
                drive.setScaleX(preferences().getBoolean("mirror", false) ? -1 : 1);
                swipeable(drive);
            }
            warning = look.text(this, "", 20, 0xffffffff, look.heavy);
            warning.setGravity(Gravity.CENTER);
            warning.setPadding(look.dp(22), look.dp(10), look.dp(22), look.dp(10));
            warning.setBackground(look.box(look.danger, 0xffffffff, 14));
            warning.setVisibility(View.GONE);
            warning.setScaleX(preferences().getBoolean("mirror", false) ? -1 : 1);
            FrameLayout.LayoutParams above = new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
            above.bottomMargin = look.dp(28);
            body.addView(warning, above);
            flag = look.text(this, "", 22, 0xff000000, look.heavy);
            flag.setGravity(Gravity.CENTER);
            flag.setPadding(look.dp(34), look.dp(9), look.dp(34), look.dp(9));
            flag.setVisibility(View.GONE);
            flag.setScaleX(preferences().getBoolean("mirror", false) ? -1 : 1);
            FrameLayout.LayoutParams below = new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.CENTER_HORIZONTAL);
            below.topMargin = look.dp(54);
            body.addView(flag, below);
        } else if (page == Page.GAMES) {
            gamesPage = new GamesPage(this, look, () -> serverUrl, this::picture, this::startGame, preferences().getString("pc_games", ""),
                    getResources().getConfiguration().screenWidthDp);
            body.addView(gamesPage.view(), new FrameLayout.LayoutParams(-1, -1));
        } else if (page == Page.RIG) {
            rig = new RigPage(this, look, () -> serverUrl, () -> accountName, preferences(), getResources().getConfiguration().screenWidthDp >= 700);
            body.addView(rig.view(), new FrameLayout.LayoutParams(-1, -1));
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
            else {
                settingsScroll = scroll;
                settings(list);
            }
        }
        refresh();
    }

    private void closeRig() {
        if (rig != null) rig.stop();
        rig = null;
        if (gamesPage != null) gamesPage.stop();
        gamesPage = null;
    }

    // ----- Live values -----

    private void openDrive() {
        if (screen != Screen.APP || page == Page.DRIVE) return;
        page = Page.DRIVE;
        if (client != null) client.wantEverything(everything());
        showApp();
    }

    @Override public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        QrScan.permissionAnswered(this, request, results);
    }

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
        // With no game the layouts stay as they were, so a pause does not move things about.
        if (!raw.trim().isEmpty() && isTruck(raw) != trucking) {
            trucking = isTruck(raw);
            if (page == Page.DRIVE) main.post(() -> { if (screen == Screen.APP && page == Page.DRIVE) showApp(); });
        }
        if (connected && now != null) {
            boolean started = !gameOn && !raw.trim().isEmpty();
            gameOn = !raw.trim().isEmpty();
            if (started && page != Page.DRIVE && preferences().getBoolean("auto_drive", true)) main.post(this::openDrive);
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
        if (dash != null) dash.show(now, live && fresh(), units.speed());
        if (board != null) board.show(now, live && fresh(), units);
        if (live && fresh()) liveAt = SystemClock.elapsedRealtime();
        showWarning(now, live && fresh());
        showFlag(now, live && fresh());
        wheelButtons(now);
        if (dataList != null) showData(now);
    }

    private TextView warning;

    /** The PC's warnings, flashing over whichever layout is up. */
    private void showWarning(TelemetryFrame now, boolean live) {
        if (warning == null) return;
        boolean wanted = live && now != null && !now.alerts.isEmpty() && preferences().getBoolean("warnings", true);
        warning.setVisibility(wanted ? View.VISIBLE : View.GONE);
        if (!wanted) return;
        set(warning, "\u26a0  " + android.text.TextUtils.join("  \u00b7  ", now.alerts));
        warning.setAlpha((SystemClock.elapsedRealtime() / 450) % 2 == 0 ? 1f : 0.55f);
    }

    private TextView flag;
    private String flagShown = "";

    private void showFlag(TelemetryFrame now, boolean live) {
        if (flag == null) return;
        String name = live && now != null && preferences().getBoolean("flags", true) ? now.flag : "";
        flag.setVisibility(name.isEmpty() ? View.GONE : View.VISIBLE);
        if (name.isEmpty()) return;
        if (!name.equals(flagShown) || flag.getBackground() == null) {
            flagShown = name;
            int colour = name.equals("Yellow") ? 0xffffd60a : name.equals("Blue") ? 0xff3d8bff : name.equals("Red") ? 0xffff3b30
                    : name.equals("Black") ? 0xff111111 : 0xffffffff;
            flag.setBackground(look.box(colour, 0xffffffff, 14));
            flag.setTextColor(name.equals("Black") || name.equals("Blue") || name.equals("Red") ? 0xffffffff : 0xff000000);
            set(flag, "\u2691  " + name.toUpperCase(java.util.Locale.getDefault()) + (name.equals("Penalty") ? "" : " FLAG"));
        }
        flag.setAlpha((SystemClock.elapsedRealtime() / 450) % 2 == 0 ? 1f : 0.7f);
    }

    /** The wheel button being waited for in Settings: "wheel_next", "wheel_prev" or none. */
    private String learning;
    /** The press last seen, so that only new ones count. */
    private long pressSeen = -1;

    /** Changes layout with the wheel buttons chosen for it. Off until turned on in Settings. */
    private void wheelButtons(TelemetryFrame now) {
        if (!connected || now == null) {
            pressSeen = -1;
            return;
        }
        long before = pressSeen;
        pressSeen = now.pressSequence;
        if (before < 0 || before == now.pressSequence || now.pressKey.isEmpty()) return;
        if (learning != null) {
            preferences().edit().putString(learning, now.pressKey).putString(learning + "_name", now.pressName).apply();
            learning = null;
            main.post(this::restyle);
            return;
        }
        if (page != Page.DRIVE || !preferences().getBoolean("wheel_pages", false)) return;
        int step = now.pressKey.equals(preferences().getString("wheel_next", "")) ? 1
                : now.pressKey.equals(preferences().getString("wheel_prev", "")) ? -1 : 0;
        // Posted, as changing the layout redraws the screen this is being called for.
        if (step != 0) main.post(() -> { if (screen == Screen.APP && page == Page.DRIVE) chooseLayout(layout() + step); });
    }

    private void wheelChoice(LinearLayout card, String title, String key) {
        String chosen = preferences().getString(key + "_name", "");
        boolean waiting = key.equals(learning);
        option(card, title, pills(new String[]{waiting ? "Cancel" : chosen.isEmpty() ? "Set" : "Change"}, -1, 36, picked -> {
            learning = waiting ? null : key;
            restyle();
        }));
        card.addView(look.text(this, waiting ? "Press the button on your wheel now." : chosen.isEmpty() ? "No button chosen." : chosen,
                11, waiting ? look.accent : look.muted, look.regular));
    }

    private void pressButton(int button) {
        if (preferences().getString("control_token", "").isEmpty()) {
            tell("Pair on the Rig page to use these buttons.");
            return;
        }
        try {
            act(new JSONObject().put("action", "button").put("button", button), answer -> {
                if (answer != 200) tell(answer == 401 ? "Pair on the Rig page again, and check it is allowed on your PC."
                        : answer == 0 ? "Cannot reach your PC." : "Your PC could not press it. It needs vJoy, and an up to date KimDog Controller.");
            });
        } catch (org.json.JSONException never) { /* Only plain values are put in. */ }
    }

    // ----- Dimming -----

    /** How long with no game and no touch before the screen is turned down. */
    private static final long DIM_AFTER_MS = 60_000;
    private long touchedAt = SystemClock.elapsedRealtime(), liveAt;

    private void dimWhenIdle() {
        boolean idle = screen == Screen.APP && preferences().getBoolean("dim", true)
                && SystemClock.elapsedRealtime() - Math.max(touchedAt, liveAt) > DIM_AFTER_MS;
        WindowManager.LayoutParams window = getWindow().getAttributes();
        float wanted = idle ? 0.02f : WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE;
        if (window.screenBrightness == wanted) return;
        window.screenBrightness = wanted;
        getWindow().setAttributes(window);
    }

    @Override public boolean dispatchTouchEvent(android.view.MotionEvent event) {
        touchedAt = SystemClock.elapsedRealtime();
        dimWhenIdle();
        return super.dispatchTouchEvent(event);
    }

    /** What readings are shown in, read again whenever the screen is rebuilt. */
    private Units units;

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
            for (Map.Entry<String, Double> entry : now.extra.entrySet()) {
                Units.Reading shown = units.show(entry.getKey(), entry.getValue(), "");
                rows.add(new Object[]{"e" + entry.getKey(), shown.name, shown.value, format, shown.unit});
            }
            for (TelemetryFrame.Channel channel : now.nativeChannels) {
                Units.Reading shown = units.show(channel.label, channel.value, channel.unit);
                rows.add(new Object[]{"n" + channel.id, shown.name, shown.value, steady, shown.unit});
            }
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

    private static final String[] SETTING_TABS = {"General", "Dashboard", "Units", "Appearance"};
    private int settingsTab;

    private void settings(LinearLayout list) {
        list.addView(pills(SETTING_TABS, settingsTab, 44, picked -> {
            if (picked == settingsTab) return;
            settingsTab = picked;
            showPage();
        }));
        boolean wide = getResources().getConfiguration().screenWidthDp >= 700;
        LinearLayout first = column(), second = column();
        if (settingsTab < 2 && wide) {
            LinearLayout line = new LinearLayout(this);
            line.setBaselineAligned(false);
            line.addView(first, new LinearLayout.LayoutParams(0, -2, 1));
            LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(0, -2, 1);
            beside.leftMargin = look.dp(10);
            line.addView(second, beside);
            list.addView(line, gapAbove(2));
        } else {
            // One card alone is easier to read than one stretched right across.
            int width = Math.min(getResources().getConfiguration().screenWidthDp - 24, 760);
            list.addView(first, new LinearLayout.LayoutParams(look.dp(width), -2));
            list.addView(second, new LinearLayout.LayoutParams(look.dp(width), -2));
        }
        if (settingsTab == 0) {
            pcCard(first);
            startCard(second);
        } else if (settingsTab == 1) {
            dashboardCard(first);
            screenCard(second);
        } else if (settingsTab == 2) unitsCard(first);
        else appearanceCard(first);
    }

    private LinearLayout column() {
        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        return column;
    }

    /** Where the app opens: Drive, or wherever it was left. */
    private Page startPage() {
        if (!preferences().getString("open_on", "drive").equals("last")) return Page.DRIVE;
        try { return Page.valueOf(preferences().getString("last_page", Page.DRIVE.name())); }
        catch (IllegalArgumentException gone) { return Page.DRIVE; }
    }

    private void startCard(LinearLayout column) {
        LinearLayout card = card(column, "Starting Up", "What you see when the app and your games start.");
        option(card, "Open On", pills(new String[]{"Drive", "Last Page"}, preferences().getString("open_on", "drive").equals("last") ? 1 : 0, 36, picked -> {
            preferences().edit().putString("open_on", picked == 1 ? "last" : "drive").putString("last_page", page.name()).apply();
            restyle();
        }));
        option(card, "Open Drive When a Game Starts", toggle(preferences().getBoolean("auto_drive", true),
                on -> preferences().edit().putBoolean("auto_drive", on).apply()));
    }

    private JSONObject pcLook() {
        try { return new JSONObject(preferences().getString("pc_look", "")); }
        catch (Exception notHeardYet) { return new JSONObject(); }
    }

    private void pcCard(LinearLayout column) {
        JSONObject pc = pcLook();
        String name = pc.optString("pcName", "");
        LinearLayout card = card(column, name.isEmpty() ? "Your PC" : name,
                connected ? "Connected to KimDog Controller on this PC." : "Looking for this PC…");
        option(card, "Connection", look.text(this, wired() ? "USB Cable" : "Wi-Fi", 13, look.text, look.semi));
        if (!wired()) option(card, "Address", look.text(this, serverUrl.replace("http://", ""), 13, look.text, look.mono));
        if (!accountName.isEmpty()) option(card, "KimDog Studios Account", look.text(this, accountName, 13, look.text, look.semi));
        if (!pc.optString("version").isEmpty()) option(card, "PC App", look.text(this, pc.optString("version"), 13, look.text, look.mono));
        option(card, "This App", look.text(this, version(), 13, look.text, look.mono));
        option(card, "First-Time Setup", pills(new String[]{"Run Again"}, -1, 36, picked -> showSetup()));
        option(card, "Connect Another Way", pills(new String[]{"Change"}, -1, 36, picked -> {
            preferences().edit().remove("last_mode").apply();
            showChoice();
        }));
    }

    private void dashboardCard(LinearLayout column) {
        LinearLayout card = card(column, "Dashboard", "How this device reads while you drive.");
        int shiftAt = preferences().getInt("shift_at", 95);
        option(card, "Shift Flash at Max Revs", pills(new String[]{"−", shiftAt + "%", "+"}, 1, 36, picked -> {
            if (picked == 1) return;
            preferences().edit().putInt("shift_at", Math.max(70, Math.min(99, shiftAt + picked - 1))).apply();
            restyle();
        }));
        option(card, "Mirror for a Windscreen", toggle(preferences().getBoolean("mirror", false),
                on -> preferences().edit().putBoolean("mirror", on).apply()));
        card.addView(look.text(this, "Flips Drive back to front, to reflect off glass as a head-up display.", 11, look.muted, look.regular));
        option(card, "Warnings While Driving", toggle(preferences().getBoolean("warnings", true),
                on -> preferences().edit().putBoolean("warnings", on).apply()));
        option(card, "Race Flags", toggle(preferences().getBoolean("flags", true),
                on -> preferences().edit().putBoolean("flags", on).apply()));
        option(card, "Wheel Buttons Change Pages", toggle(preferences().getBoolean("wheel_pages", false), on -> {
            preferences().edit().putBoolean("wheel_pages", on).apply();
            learning = null;
            restyle();
        }));
        if (preferences().getBoolean("wheel_pages", false)) {
            wheelChoice(card, "Next Page", "wheel_next");
            wheelChoice(card, "Previous Page", "wheel_prev");
            card.addView(look.text(this, "Your game still sees these buttons, so pick ones it does not use.", 11, look.muted, look.regular));
        }
    }

    private static final String[] DIRECTIONS = {"auto", "landscape", "portrait"};

    private void screenCard(LinearLayout column) {
        LinearLayout card = card(column, "Screen", "How the screen behaves on your rig.");
        option(card, "Direction", pills(new String[]{"Auto", "Landscape", "Portrait"},
                indexOf(DIRECTIONS, preferences().getString("direction", "auto")), 36, picked -> {
            preferences().edit().putString("direction", DIRECTIONS[picked]).apply();
            applyWindow();
            restyle();
        }));
        option(card, "Keep Screen Awake", toggle(preferences().getBoolean("awake", true), on -> {
            preferences().edit().putBoolean("awake", on).apply();
            applyWindow();
        }));
        option(card, "Dim When No Game", toggle(preferences().getBoolean("dim", true),
                on -> preferences().edit().putBoolean("dim", on).apply()));
    }

    private void unitsCard(LinearLayout column) {
        boolean same = preferences().getBoolean("match_units", true);
        boolean paired = !preferences().getString("control_token", "").isEmpty();
        LinearLayout card = card(column, "Units", !same ? "This device has its own units."
                : !units.fromPc ? "Your PC has not sent its units yet, so these are this device's own."
                : paired ? "The same as your PC. A change on either one shows on both."
                : "The same as your PC. To change them from here, pair on the Rig page.");
        option(card, "Same Units as PC", toggle(same, on -> {
            preferences().edit().putBoolean("match_units", on).apply();
            restyle();
        }));
        unit(card, "Speed", "distance", units.distance, new String[]{"mi", "km"}, "mph", "km/h");
        unit(card, "Temperature", "temperature", units.temperature, new String[]{"C", "F"}, "°C", "°F");
        unit(card, "Pressure", "pressure", units.pressure, new String[]{"psi", "bar"}, "psi", "bar");
        unit(card, "Engine Power", "power", units.power, new String[]{"bhp", "kW", "PS"}, "bhp", "kW", "PS");
        unit(card, "Torque", "torque", units.torque, new String[]{"Nm", "lbft"}, "N·m", "lb·ft");
        unit(card, "Fuel", "fuel", units.fuel, new String[]{"L", "gal", "usgal"}, "L", "UK gal", "US gal");
        unit(card, "Weight", "weight", units.weight, new String[]{"kg", "lb", "t"}, "kg", "lb", "t");
    }

    private void unit(LinearLayout card, String name, String key, String chosen, String[] values, String... labels) {
        option(card, name, pills(labels, indexOf(values, chosen), 36, picked -> chooseUnit(key, values[picked])));
    }

    /** A unit: the PC's while sharing its units, or else this device's own. */
    private void chooseUnit(String key, String value) {
        if (!units.fromPc) {
            SharedPreferences.Editor own = preferences().edit();
            if (key.equals("distance")) own.putString("units", value.equals("mi") ? "imperial" : "metric");
            else own.putString("unit_" + key, value);
            own.apply();
            restyle();
            return;
        }
        if (preferences().getString("control_token", "").isEmpty()) {
            tell("Pair on the Rig page to change your PC's units from here.");
            return;
        }
        final String base = serverUrl;
        try {
            act(new JSONObject().put("action", "units").put("key", key).put("value", value), answer -> {
                if (answer == 200) loadAppearance(base);
                else tell(answer == 401 ? "Pair on the Rig page again, and check it is allowed on your PC." : "Your PC did not take that change.");
            });
        } catch (org.json.JSONException never) { /* Only plain values are put in. */ }
    }

    private static final String[][] ACCENTS = {{Look.PURPLE, "Purple"}, {"#8c00ff", "KimDog Studios Purple"}, {"#3b82f6", "Blue"},
            {"#06b6d4", "Cyan"}, {"#22c55e", "Green"}, {"#f97316", "Orange"}, {"#ef4444", "Red"}, {"#ec4899", "Pink"}};
    private static final String[] THEMES = {"dark", "light", "oled", "system"};
    private static final String[] FONTS = {"geist", "mono", "system"};
    private static final String[] WEIGHTS = {"normal", "bold", "black"};

    private void appearanceCard(LinearLayout column) {
        boolean match = preferences().getBoolean("match_pc", false);
        boolean paired = !preferences().getString("control_token", "").isEmpty();
        JSONObject pc = pcLook();
        LinearLayout card = card(column, "Appearance", !match ? "This device has its own look."
                : paired ? "Following your PC. A change on either one shows on both."
                : "Following your PC. To change it from here too, pair on the Rig page.");
        option(card, "Match My PC", toggle(match, on -> {
            preferences().edit().putBoolean("match_pc", on).apply();
            restyle();
        }));

        String theme = match ? pc.optString("theme", "dark") : preferences().getString("theme", "dark");
        String accent = match ? pc.optString("accent", Look.PURPLE) : preferences().getString("accent", Look.PURPLE);
        String font = match ? pc.optString("font", "geist") : preferences().getString("font", "geist");
        String weight = match ? pc.optString("textWeight", "normal") : preferences().getString("weight", "normal");
        JSONObject made = match ? pc.optJSONObject("made") : null;

        if (made != null) {
            option(card, "Theme", look.text(this, made.optString("name"), 13, look.accent, look.semi));
            card.addView(look.text(this, "Your own theme from the PC, colours and all.", 11, look.muted, look.regular));
        }
        label(card, made != null ? "Or Switch To" : "Theme");
        card.addView(pills(new String[]{"Dark", "Light", "OLED", "Auto"}, made != null ? -1 : indexOf(THEMES, theme), 38,
                picked -> choose("theme", "theme", THEMES[picked])));

        if (made == null) {
            label(card, "Accent Colour");
            card.addView(swatches(accent));
        }

        label(card, "Font");
        LinearLayout fonts = pills(new String[]{"Geist", "Geist Mono", "Device"}, indexOf(FONTS, font), 44,
                picked -> choose("font", "font", FONTS[picked]));
        // Each choice is written in its own font.
        for (int i = 0; i < FONTS.length; i++) ((TextView) fonts.getChildAt(i)).setTypeface(Look.faces(this, FONTS[i])[1]);
        card.addView(fonts);

        label(card, "Text Weight");
        card.addView(pills(new String[]{"Normal", "Bold", "Extra Bold"}, indexOf(WEIGHTS, weight), 38,
                picked -> choose("textWeight", "weight", WEIGHTS[picked])));
    }

    private static int indexOf(String[] all, String value) {
        for (int i = 0; i < all.length; i++) if (all[i].equals(value)) return i;
        return 0;
    }

    private void label(LinearLayout card, String text) {
        card.addView(look.text(this, text, 14, look.text, look.regular), gapAbove(14));
        ((LinearLayout.LayoutParams) card.getChildAt(card.getChildCount() - 1).getLayoutParams()).bottomMargin = look.dp(8);
    }

    private View swatches(String chosen) {
        List<String[]> all = new ArrayList<>();
        Collections.addAll(all, ACCENTS);
        boolean known = false;
        for (String[] one : ACCENTS) known |= one[0].equalsIgnoreCase(chosen);
        if (!known) all.add(new String[]{chosen, "Your Own"});
        android.widget.GridLayout grid = new android.widget.GridLayout(this);
        grid.setColumnCount(getResources().getConfiguration().screenWidthDp >= 700 ? 8 : 6);
        for (String[] one : all) {
            boolean on = one[0].equalsIgnoreCase(chosen);
            View dot = new View(this);
            android.graphics.drawable.GradientDrawable fill = oval(Look.colour(one[0], look.accent), 0);
            if (on) fill.setStroke(look.dp(3), look.text);
            dot.setBackground(fill);
            dot.setContentDescription(one[1]);
            dot.setSelected(on);
            dot.setClickable(true);
            dot.setOnClickListener(v -> choose("accent", "accent", one[0]));
            android.widget.GridLayout.LayoutParams params = new android.widget.GridLayout.LayoutParams();
            params.width = look.dp(34);
            params.height = look.dp(34);
            params.setMargins(0, 0, look.dp(10), look.dp(8));
            grid.addView(dot, params);
        }
        return grid;
    }

    private interface Flip { void flipped(boolean on); }

    private Switch toggle(boolean on, Flip flip) {
        Switch control = new Switch(this);
        control.setChecked(on);
        control.setThumbTintList(ColorStateList.valueOf(0xffffffff));
        control.setTrackTintList(new ColorStateList(new int[][]{{android.R.attr.state_checked}, {}}, new int[]{look.accent, look.muted}));
        control.setOnCheckedChangeListener((button, now) -> flip.flipped(now));
        return control;
    }

    /** Redraws with the look now chosen, leaving the settings where they were scrolled to. */
    private void restyle() {
        look = Look.from(this, preferences());
        if (screen != Screen.APP) return;
        boolean menuOpen = menuPanel != null;
        int scrolled = settingsScroll == null ? 0 : settingsScroll.getScrollY();
        showApp();
        if (settingsScroll != null) {
            final ScrollView now = settingsScroll;
            now.post(() -> now.scrollTo(0, scrolled));
        }
        if (menuOpen) {
            openMenu();
            menuPanel.animate().cancel();
            menuPanel.setTranslationX(0);
        }
    }

    /** A change to the look: this device's own, or the PC's while matching it. */
    private void choose(String pcKey, String ownKey, String value) {
        if (!preferences().getBoolean("match_pc", false)) {
            preferences().edit().putString(ownKey, value).apply();
            restyle();
            return;
        }
        String token = preferences().getString("control_token", "");
        if (token.isEmpty()) {
            tell("Pair on the Rig page to change your PC's look from here.");
            return;
        }
        final String base = serverUrl;
        try {
            act(new JSONObject().put("action", "appearance").put("key", pcKey).put("value", value), answer -> {
                if (answer == 200) loadAppearance(base);
                else tell(answer == 401 ? "Pair on the Rig page again, and check it is allowed on your PC." : "Your PC did not take that change.");
            });
        } catch (org.json.JSONException never) { /* Only plain values are put in. */ }
    }

    private void startGame(String game) {
        if (preferences().getString("control_token", "").isEmpty()) {
            tell("Pair on the Rig page to start games from here.");
            return;
        }
        try {
            act(new JSONObject().put("action", "launch").put("game", game), answer -> tell(answer == 200 ? "Starting it on your PC…"
                    : answer == 401 ? "Pair on the Rig page again, and check it is allowed on your PC." : "Your PC could not start it."));
        } catch (org.json.JSONException never) { /* Only plain values are put in. */ }
    }

    private interface Answered { void with(int status); }

    /** Asks the PC to do something, as the paired device. */
    private void act(JSONObject action, Answered then) {
        final String base = serverUrl, token = preferences().getString("control_token", "");
        Thread worker = new Thread(() -> {
            int status = 0;
            try {
                byte[] send = action.toString().getBytes(StandardCharsets.UTF_8);
                HttpURLConnection connection = (HttpURLConnection) new URL(base + "/api/control/do").openConnection();
                connection.setConnectTimeout(3000);
                connection.setReadTimeout(5000);
                connection.setRequestMethod("POST");
                connection.setDoOutput(true);
                connection.setRequestProperty("Authorization", "Bearer " + token);
                connection.setRequestProperty("Content-Type", "application/json");
                try (java.io.OutputStream out = connection.getOutputStream()) { out.write(send); }
                status = connection.getResponseCode();
                connection.disconnect();
            } catch (Exception unreachable) { /* Reported by the answer. */ }
            final int answer = status;
            main.post(() -> then.with(answer));
        }, "kimdog-action");
        worker.setDaemon(true);
        worker.start();
    }

    private void tell(String message) {
        android.widget.Toast.makeText(this, message, android.widget.Toast.LENGTH_LONG).show();
    }

    /** The PC's name and look, asked for while the app is in view so a change there shows here. */
    private void loadAppearance(String base) {
        if (loadingLook) return;
        loadingLook = true;
        final String token = preferences().getString("control_token", "");
        Thread worker = new Thread(() -> {
            String body = "";
            // A paired device says who it is, so the PC can show when it was last used.
            try { body = new String(read(base + "/api/appearance", token), StandardCharsets.UTF_8); }
            catch (Exception unavailable) { /* Away, or an older PC app. */ }
            final String heard = body;
            String drawn = "";
            try { drawn = new String(read(base + "/api/dashboards"), StandardCharsets.UTF_8); }
            catch (Exception unavailable) { /* Away, or an older PC app. */ }
            final String boards = drawn;
            main.post(() -> {
                loadingLook = false;
                if (boards.startsWith("[") && base.equals(serverUrl) && !boards.equals(preferences().getString("pc_boards", "[]"))) {
                    preferences().edit().putString("pc_boards", boards).apply();
                    if (screen == Screen.APP && page == Page.DRIVE) showApp();
                }
                if (!heard.startsWith("{") || !base.equals(serverUrl) || heard.equals(preferences().getString("pc_look", ""))) return;
                preferences().edit().putString("pc_look", heard).apply();
                // Only a change of look, units or PC redraws anything.
                boolean otherUnits = units != null && !units.show("", 1, "W").unit.equals(Units.from(preferences()).show("", 1, "W").unit);
                units = Units.from(preferences());
                if (preferences().getBoolean("match_pc", false) || page == Page.SETTINGS || page == Page.RIG || otherUnits) restyle();
            });
        }, "kimdog-appearance");
        worker.setDaemon(true);
        worker.start();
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
        card.setBackground(look.box(look.surface, look.edge, 8));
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

    private static byte[] read(String url) throws Exception { return read(url, ""); }

    private static byte[] read(String url, String token) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        if (!token.isEmpty()) connection.setRequestProperty("Authorization", "Bearer " + token);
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
                readArtworkList(new String(read(base + "/game-artwork.json"), StandardCharsets.UTF_8));
                main.post(() -> {
                    artShown = null;
                    if (gamesPage != null) gamesPage.redraw();
                    refresh();
                });
            } catch (Exception unavailable) { android.util.Log.w("KimDog", "No list of game pictures: " + unavailable); }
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
                    picture = Pictures.small(bytes, look.dp(66));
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

    private void showArt(String game) {
        if (art == null) return;
        String key = normalise(game);
        if (key.equals(artShown)) return;
        artShown = key;
        picture(game, art);
    }

    /** Puts a game's cover into a view, fetching it once. The app's own mark stands in until then. */
    private void picture(String game, ImageView into) {
        String key = normalise(game);
        into.setTag(key);
        Bitmap cached = artworkCache.get(key);
        if (cached != null) { into.setImageBitmap(cached); return; }
        into.setImageResource(R.mipmap.ic_launcher);
        artLoader.execute(() -> {
            Bitmap ready = cover(key);
            if (ready != null) main.post(() -> { if (key.equals(into.getTag())) into.setImageBitmap(ready); });
        });
    }

    /** A game's cover, from memory, this device or the web. Off the main thread. */
    private Bitmap cover(String key) {
        if (key.isEmpty()) return null;
        Bitmap cached = artworkCache.get(key);
        if (cached != null) return cached;
        String source = artworkUrls.get(key);
        if (source == null) {
            for (Map.Entry<String, String> item : artworkUrls.entrySet()) {
                if (key.contains(item.getKey()) || item.getKey().contains(key)) { source = item.getValue(); break; }
            }
        }
        if (source == null) return null;
        try {
            // Store covers are far larger than what is shown; a small copy is decoded.
            Bitmap picture = Pictures.load(this, source, look.dp(120));
            if (picture != null) artworkCache.put(key, picture);
            return picture;
        } catch (Exception offline) {
            android.util.Log.w("KimDog", "No picture for " + key + ": " + offline);
            return null;
        }
    }

    private void readArtworkList(String json) {
        try {
            JSONObject list = new JSONObject(json);
            java.util.Iterator<String> names = list.keys();
            while (names.hasNext()) {
                String name = names.next();
                JSONObject entry = list.optJSONObject(name);
                String source = entry == null ? "" : entry.optString("source", "");
                if (!source.isEmpty()) artworkUrls.put(normalise(name), source);
            }
        } catch (org.json.JSONException unreadable) {
            android.util.Log.w("KimDog", "No list of game pictures: " + unreadable);
        }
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
            // Asked for on connecting, which fails if the PC app was only just starting.
            if (now && artworkUrls.isEmpty()) loadFromPc(serverUrl);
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
