package com.kimdog_studios.kimdog_controller;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.view.Gravity;
import android.view.Choreographer;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;

import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;

import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.Set;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.atomic.AtomicBoolean;

import org.json.JSONObject;

public final class MainActivity extends Activity implements TelemetryClient.Listener {
    private static final int BG = Color.rgb(10, 14, 24);
    private static final int PANEL = Color.rgb(23, 29, 45);
    private static final int TILE = Color.rgb(14, 19, 31);
    private static final int BORDER = Color.rgb(48, 58, 79);
    private static final int TEXT = Color.rgb(240, 244, 255);
    private static final int MUTED = Color.rgb(157, 173, 205);
    private static final int BLUE = Color.rgb(82, 153, 255);
    private static final int GREEN = Color.rgb(40, 211, 164);

    private final android.os.Handler main = new android.os.Handler(android.os.Looper.getMainLooper());
    private TextView connection;
    private TextView gameName;
    private TextView gameNote;
    private TextView heroSpeed;
    private TextView heroUnit;
    private ImageView gameArtwork;
    private TextView rpmValue;
    private TextView maxRpmValue;
    private TextView gearValue;
    private TextView lastUpdate;
    private LinearLayout vehicleGrid;
    private LinearLayout inputsGrid;
    private LinearLayout channelGrid;
    private LinearLayout extraGrid;
    private LinearLayout extraSection;
    private Button moreButton;
    private volatile boolean showMore;
    private String units = "auto";
    private TelemetryFrame lastFrame;
    private TelemetryClient client;
    private FrameLayout dashboardFrame;
    private LinearLayout drawer;
    private View drawerScrim;
    private ImageView accountAvatar;
    private TextView accountName;
    private TextView accountAction;
    private TextView accountStatus;
    private boolean accountSignedIn;
    private Button unitsButton;
    private String serverBaseUrl = "";
    private JSONObject accountChallenge;
    private View dashboardRoot;
    private String selectedMode = "Wired";
    private final Map<String, String> artworkUrls = new ConcurrentHashMap<>();
    private final Map<String, Bitmap> artworkCache = new ConcurrentHashMap<>();
    private final Set<String> artworkRequested = ConcurrentHashMap.newKeySet();
    private final AtomicBoolean frameRenderScheduled = new AtomicBoolean(false);
    private volatile TelemetryFrame queuedFrame;
    private String shownArtworkGame = "";
    private MetricTile rpmMetric;
    private MetricTile speedMetric;
    private MetricTile gearMetric;
    private MetricTile maxRpmMetric;
    private android.animation.ValueAnimator redlineAnimator;
    private InputTile throttleInput;
    private InputTile brakeInput;
    private InputTile clutchInput;
    private InputTile steeringInput;
    private long lastDetailRenderAt;
    private String lastSummaryStructure = "";
    private String lastDetailsStructure = "";
    private final Map<String, TextView> channelValueViews = new HashMap<>();
    private static final ThreadLocal<NumberFormat> NUMBER_FORMAT = ThreadLocal.withInitial(() -> NumberFormat.getNumberInstance(Locale.getDefault()));
    private final Choreographer.FrameCallback telemetryFrameCallback = frameTimeNanos -> renderQueuedFrame();
    private final Runnable refreshAge = new Runnable() {
        @Override public void run() {
            if (lastFrame != null && lastUpdate != null) lastUpdate.setText("Last data " + ageText());
            main.postDelayed(this, 1000);
        }
    };

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().setStatusBarColor(BG);
        getWindow().setNavigationBarColor(BG);
        getWindow().getDecorView().setSystemUiVisibility(0);
        units = getPreferences(MODE_PRIVATE).getString("units", "auto");
        showConnectionChoice();
        main.post(refreshAge);
    }

    private void showConnectionChoice() {
        LinearLayout root = new LinearLayout(this); root.setOrientation(LinearLayout.VERTICAL); root.setGravity(Gravity.CENTER_VERTICAL); root.setPadding(dp(28), dp(28), dp(28), dp(28)); root.setBackgroundColor(BG);
        ImageView logo = new ImageView(this); logo.setImageResource(R.mipmap.ic_launcher); logo.setScaleType(ImageView.ScaleType.FIT_CENTER);
        LinearLayout.LayoutParams logoParams = new LinearLayout.LayoutParams(dp(104), dp(104)); logoParams.gravity = Gravity.CENTER_HORIZONTAL; root.addView(logo, logoParams);
        TextView title = text("KimDog Controller", 27, TEXT, true); title.setGravity(Gravity.CENTER); LinearLayout.LayoutParams titleParams = new LinearLayout.LayoutParams(-1, -2); titleParams.topMargin = dp(14); root.addView(title, titleParams);
        TextView subtitle = text("Choose how this tablet connects to your PC", 15, MUTED, false); subtitle.setGravity(Gravity.CENTER); LinearLayout.LayoutParams subParams = new LinearLayout.LayoutParams(-1, -2); subParams.topMargin = dp(8); root.addView(subtitle, subParams);
        Button wired = button("Connect by USB cable"); wired.setTextSize(17); LinearLayout.LayoutParams wiredParams = new LinearLayout.LayoutParams(-1, dp(60)); wiredParams.topMargin = dp(34); root.addView(wired, wiredParams);
        TextView wiredHint = text("Fast and reliable · ADB USB debugging required", 12, MUTED, false); wiredHint.setGravity(Gravity.CENTER); LinearLayout.LayoutParams wiredHintParams = new LinearLayout.LayoutParams(-1, -2); wiredHintParams.topMargin = dp(7); root.addView(wiredHint, wiredHintParams);
        Button wireless = button("Connect over Wi-Fi"); wireless.setTextSize(17); LinearLayout.LayoutParams wirelessParams = new LinearLayout.LayoutParams(-1, dp(60)); wirelessParams.topMargin = dp(22); root.addView(wireless, wirelessParams);
        TextView wirelessHint = text("Find KimDog Controller on this network automatically", 12, MUTED, false); wirelessHint.setGravity(Gravity.CENTER); LinearLayout.LayoutParams wirelessHintParams = new LinearLayout.LayoutParams(-1, -2); wirelessHintParams.topMargin = dp(7); root.addView(wirelessHint, wirelessHintParams);
        wired.setOnClickListener(v -> beginConnection("http://127.0.0.1:8765", "Wired"));
        wireless.setOnClickListener(v -> showWirelessSetup());
        setContentView(root);
        ViewCompat.setOnApplyWindowInsetsListener(root, (view, insets) -> { Insets bars = insets.getInsets(WindowInsetsCompat.Type.systemBars()); view.setPadding(dp(28), bars.top + dp(16), dp(28), bars.bottom + dp(16)); return insets; });
    }

    private void showWirelessSetup() {
        LinearLayout root = new LinearLayout(this); root.setOrientation(LinearLayout.VERTICAL); root.setGravity(Gravity.CENTER_VERTICAL); root.setPadding(dp(28), dp(28), dp(28), dp(28)); root.setBackgroundColor(BG);
        TextView title = text("Finding your PC", 26, TEXT, true); root.addView(title);
        TextView status = text("Searching this Wi-Fi for KimDog Controller…", 15, MUTED, false); LinearLayout.LayoutParams statusParams = new LinearLayout.LayoutParams(-1, -2); statusParams.topMargin = dp(10); root.addView(status, statusParams);
        EditText manual = new EditText(this); manual.setSingleLine(true); manual.setTextColor(TEXT); manual.setHintTextColor(MUTED); manual.setHint("http://192.168.1.10:8765"); manual.setTextSize(15); manual.setInputType(android.text.InputType.TYPE_CLASS_TEXT | android.text.InputType.TYPE_TEXT_VARIATION_URI); manual.setImeOptions(EditorInfo.IME_ACTION_GO); manual.setPadding(dp(12), 0, dp(10), 0); manual.setBackground(round(TILE, BORDER, 10)); manual.setText(getPreferences(MODE_PRIVATE).getString("wireless_server", ""));
        LinearLayout.LayoutParams inputParams = new LinearLayout.LayoutParams(-1, dp(50)); inputParams.topMargin = dp(20); root.addView(manual, inputParams);
        Button connectButton = button("Connect to this PC"); LinearLayout.LayoutParams connectParams = new LinearLayout.LayoutParams(-1, dp(54)); connectParams.topMargin = dp(10); root.addView(connectButton, connectParams);
        Button again = button("Search again"); LinearLayout.LayoutParams againParams = new LinearLayout.LayoutParams(-1, dp(48)); againParams.topMargin = dp(8); root.addView(again, againParams);
        Button back = button("Back"); LinearLayout.LayoutParams backParams = new LinearLayout.LayoutParams(-1, dp(48)); backParams.topMargin = dp(8); root.addView(back, backParams);
        View.OnClickListener connectManual = v -> { String value = manual.getText().toString().trim(); if (value.isEmpty()) { manual.setError("Enter the PC address"); return; } beginConnection(value, "Wireless"); };
        connectButton.setOnClickListener(connectManual); manual.setOnEditorActionListener((v, action, event) -> { if (action == EditorInfo.IME_ACTION_GO || action == EditorInfo.IME_ACTION_DONE) { connectManual.onClick(v); return true; } return false; });
        again.setOnClickListener(v -> showWirelessSetup()); back.setOnClickListener(v -> showConnectionChoice());
        setContentView(root);
        Thread discovery = new Thread(() -> {
            String found = null;
            try (DatagramSocket socket = new DatagramSocket()) {
                socket.setBroadcast(true); socket.setSoTimeout(1800);
                byte[] query = "KIMDOG_CONTROLLER_DISCOVER_V1".getBytes(StandardCharsets.UTF_8);
                socket.send(new DatagramPacket(query, query.length, InetAddress.getByName("255.255.255.255"), 8766));
                long deadline = System.currentTimeMillis() + 2200;
                while (System.currentTimeMillis() < deadline && found == null) {
                    byte[] bytes = new byte[96]; DatagramPacket packet = new DatagramPacket(bytes, bytes.length); socket.receive(packet);
                    String reply = new String(packet.getData(), packet.getOffset(), packet.getLength(), StandardCharsets.UTF_8);
                    if (reply.startsWith("KIMDOG_CONTROLLER_SERVER_V1:")) found = "http://" + packet.getAddress().getHostAddress() + ":" + reply.substring(reply.lastIndexOf(':') + 1);
                }
            } catch (Exception ignored) { }
            final String result = found;
            main.post(() -> {
                if (isFinishing() || manual.getParent() == null) return;
                if (result != null) { status.setText("Found your PC · connecting over Wi-Fi…"); manual.setText(result); beginConnection(result, "Wireless"); }
                else status.setText("PC not found automatically. Check that both devices are on the same Wi-Fi, or enter your PC address.");
            });
        }, "kimdog-wifi-discovery"); discovery.setDaemon(true); discovery.start();
    }

    private void beginConnection(String url, String mode) {
        selectedMode = mode;
        String key = mode.equals("Wireless") ? "wireless_server" : "wired_server";
        getPreferences(MODE_PRIVATE).edit().putString("last_mode", mode).putString(key, url).apply();
        buildUi();
        startClient(url);
    }

    private void showDisconnected(String detail) {
        LinearLayout root = new LinearLayout(this); root.setOrientation(LinearLayout.VERTICAL); root.setGravity(Gravity.CENTER); root.setPadding(dp(28), dp(24), dp(28), dp(24)); root.setBackgroundColor(BG);
        ImageView logo = new ImageView(this); logo.setImageResource(R.mipmap.ic_launcher); logo.setScaleType(ImageView.ScaleType.FIT_CENTER); root.addView(logo, new LinearLayout.LayoutParams(dp(84), dp(84)));
        TextView title = text("PC disconnected", 25, TEXT, true); title.setGravity(Gravity.CENTER); LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.topMargin = dp(16); root.addView(title, p);
        TextView info = text("Trying to reconnect over " + selectedMode + "…\n" + detail, 14, MUTED, false); info.setGravity(Gravity.CENTER); LinearLayout.LayoutParams ip = new LinearLayout.LayoutParams(-1, -2); ip.topMargin = dp(10); root.addView(info, ip);
        Button retry = button("Reconnect now"); LinearLayout.LayoutParams rp = new LinearLayout.LayoutParams(-1, dp(52)); rp.topMargin = dp(24); root.addView(retry, rp);
        Button change = button("Change connection method"); LinearLayout.LayoutParams cp = new LinearLayout.LayoutParams(-1, dp(52)); cp.topMargin = dp(10); root.addView(change, cp);
        retry.setOnClickListener(v -> startClient(getPreferences(MODE_PRIVATE).getString(selectedMode.equals("Wireless") ? "wireless_server" : "wired_server", selectedMode.equals("Wired") ? "http://127.0.0.1:8765" : "")));
        change.setOnClickListener(v -> { if (client != null) { client.stop(); client = null; } showConnectionChoice(); });
        setContentView(root);
    }

    private void buildUi() {
        FrameLayout root = new FrameLayout(this); root.setBackgroundColor(BG);
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(BG);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setPadding(dp(18), dp(12), dp(18), dp(26));
        scroll.addView(page);
        root.addView(scroll, new FrameLayout.LayoutParams(-1, -1));
        dashboardFrame = root;
        dashboardRoot = root;
        setContentView(root);

        LinearLayout header = new LinearLayout(this);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setPadding(0, dp(4), 0, dp(18));
        TextView menu = text("☰", 25, TEXT, true); menu.setGravity(Gravity.CENTER); menu.setContentDescription("Open menu");
        LinearLayout.LayoutParams menuParams = new LinearLayout.LayoutParams(dp(42), dp(44)); menuParams.rightMargin = dp(8); header.addView(menu, menuParams); menu.setOnClickListener(v -> toggleDrawer(true));
        ImageView logo = new ImageView(this);
        logo.setImageResource(R.mipmap.ic_launcher);
        logo.setScaleType(ImageView.ScaleType.CENTER_CROP);
        header.addView(logo, new LinearLayout.LayoutParams(dp(44), dp(44)));
        LinearLayout brand = new LinearLayout(this); brand.setOrientation(LinearLayout.VERTICAL);
        TextView title = text("KimDog Controller", 20, TEXT, true);
        brand.addView(title); brand.addView(text("LIVE TELEMETRY", 10, MUTED, true));
        header.addView(brand, new LinearLayout.LayoutParams(0, -2, 1));
        connection = text("Connecting…", 12, MUTED, true); connection.setPadding(dp(8), dp(6), dp(8), dp(6)); connection.setBackground(round(PANEL, BORDER, 12));
        connection.setContentDescription("Connection mode. Tap to switch between USB and Wi-Fi.");
        connection.setOnClickListener(v -> { if (client != null) { client.stop(); client = null; } showConnectionChoice(); });
        header.addView(connection);
        page.addView(header);

        drawerScrim = new View(this); drawerScrim.setBackgroundColor(0x99000000); drawerScrim.setVisibility(View.GONE);
        root.addView(drawerScrim, new FrameLayout.LayoutParams(-1, -1)); drawerScrim.setOnClickListener(v -> toggleDrawer(false));
        drawer = new LinearLayout(this); drawer.setOrientation(LinearLayout.VERTICAL); drawer.setPadding(dp(18), dp(22), dp(18), dp(20)); drawer.setBackground(round(PANEL, BORDER, 0)); drawer.setVisibility(View.GONE);
        root.addView(drawer, new FrameLayout.LayoutParams(dp(310), -1, Gravity.START));
        buildDrawer();

        LinearLayout hero = card(page); hero.setOrientation(LinearLayout.HORIZONTAL); hero.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout heroLeft = new LinearLayout(this); heroLeft.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams heroLeftParams = new LinearLayout.LayoutParams(0, -2, 1);
        heroLeft.addView(text("CURRENT SESSION", 10, MUTED, true));
        gameName = text("Waiting for a game", 24, TEXT, true); LinearLayout.LayoutParams gameParams = new LinearLayout.LayoutParams(-1, -2); gameParams.topMargin = dp(6); heroLeft.addView(gameName, gameParams);
        gameNote = text("Start a supported game to see live telemetry.", 13, MUTED, false); gameNote.setPadding(0, dp(6), 0, 0); heroLeft.addView(gameNote);
        gameArtwork = new ImageView(this); gameArtwork.setImageResource(R.mipmap.ic_launcher); gameArtwork.setScaleType(ImageView.ScaleType.CENTER_CROP); gameArtwork.setBackground(round(TILE, BORDER, 10));
        LinearLayout.LayoutParams artworkParams = new LinearLayout.LayoutParams(dp(118), dp(74)); artworkParams.rightMargin = dp(12); hero.addView(gameArtwork, artworkParams);
        hero.addView(heroLeft, heroLeftParams);
        LinearLayout speedBox = new LinearLayout(this); speedBox.setOrientation(LinearLayout.VERTICAL); speedBox.setGravity(Gravity.CENTER);
        heroSpeed = text("—", 38, TEXT, true); heroSpeed.setGravity(Gravity.CENTER); heroUnit = text("km/h", 12, MUTED, false); heroUnit.setGravity(Gravity.CENTER);
        speedBox.addView(heroSpeed); speedBox.addView(heroUnit); hero.addView(speedBox, new LinearLayout.LayoutParams(dp(94), -2));

        LinearLayout primary = new LinearLayout(this); primary.setOrientation(LinearLayout.VERTICAL);
        LinearLayout vehicleCard = card(primary); vehicleCard.addView(text("Vehicle", 16, TEXT, true));
        vehicleGrid = grid(vehicleCard);
        rpmMetric = new MetricTile("Engine speed"); speedMetric = new MetricTile("Vehicle speed"); gearMetric = new MetricTile("Gear"); maxRpmMetric = new MetricTile("Maximum RPM");
        vehicleGrid.addView(rpmMetric.root); vehicleGrid.addView(speedMetric.root); vehicleGrid.addView(gearMetric.root); vehicleGrid.addView(maxRpmMetric.root);
        LinearLayout driverCard = card(primary); driverCard.addView(text("Driver inputs", 16, TEXT, true));
        inputsGrid = grid(driverCard);
        throttleInput = new InputTile("Throttle"); brakeInput = new InputTile("Brake"); clutchInput = new InputTile("Clutch"); steeringInput = new InputTile("Steering");
        inputsGrid.addView(throttleInput.root); inputsGrid.addView(brakeInput.root); inputsGrid.addView(clutchInput.root); inputsGrid.addView(steeringInput.root);
        LinearLayout sessionCard = card(primary);
        LinearLayout sessionHead = new LinearLayout(this); sessionHead.setGravity(Gravity.CENTER_VERTICAL);
        sessionHead.addView(text("Session highlights", 16, TEXT, true), new LinearLayout.LayoutParams(0, -2, 1));
        lastUpdate = text("Waiting for data", 11, MUTED, false); sessionHead.addView(lastUpdate); sessionCard.addView(sessionHead);
        channelGrid = grid(sessionCard);
        moreButton = button("Show all telemetry channels"); LinearLayout.LayoutParams moreParams = new LinearLayout.LayoutParams(-1, dp(46)); moreParams.topMargin = dp(10); sessionCard.addView(moreButton, moreParams);
        extraSection = card(primary); extraSection.setVisibility(View.GONE); extraSection.addView(text("All game channels", 16, TEXT, true)); extraGrid = grid(extraSection);
        moreButton.setOnClickListener(v -> { showMore = !showMore; extraSection.setVisibility(showMore ? View.VISIBLE : View.GONE); moreButton.setText(showMore ? "Hide all telemetry channels" : "Show all telemetry channels"); render(lastFrame); });
        page.addView(primary);
    }

    private void buildDrawer() {
        TextView close = text("‹   MENU", 15, TEXT, true); close.setPadding(0, 0, 0, dp(18)); drawer.addView(close); close.setOnClickListener(v -> toggleDrawer(false));
        LinearLayout profileRow = new LinearLayout(this); profileRow.setGravity(Gravity.CENTER_VERTICAL);
        accountAvatar = new ImageView(this); accountAvatar.setImageResource(R.mipmap.ic_launcher); accountAvatar.setScaleType(ImageView.ScaleType.CENTER_CROP); accountAvatar.setBackground(round(TILE, BORDER, 50));
        profileRow.addView(accountAvatar, new LinearLayout.LayoutParams(dp(56), dp(56)));
        accountName = text("KimDog account", 16, TEXT, true); LinearLayout.LayoutParams nameParams = new LinearLayout.LayoutParams(0, -2, 1); nameParams.leftMargin = dp(12); profileRow.addView(accountName, nameParams); drawer.addView(profileRow);
        accountAction = text("Sign in", 13, BLUE, true); accountAction.setPadding(dp(2), dp(12), 0, dp(8)); drawer.addView(accountAction); accountAction.setOnClickListener(v -> { if (accountSignedIn) signOutAccount(); else startAccountSignIn(); });
        accountStatus = text("Checking the desktop account…", 11, MUTED, false); accountStatus.setPadding(0, 0, 0, dp(20)); drawer.addView(accountStatus);

        TextView settingsTitle = text("SETTINGS", 11, MUTED, true); settingsTitle.setPadding(0, dp(10), 0, dp(10)); drawer.addView(settingsTitle);
        TextView unitsLabel = text("Telemetry units", 14, TEXT, true); drawer.addView(unitsLabel);
        unitsButton = button(unitsLabel()); LinearLayout.LayoutParams unitsParams = new LinearLayout.LayoutParams(-1, dp(46)); unitsParams.topMargin = dp(8); drawer.addView(unitsButton, unitsParams);
        unitsButton.setOnClickListener(v -> {
            units = units.equals("auto") ? "imperial" : units.equals("imperial") ? "metric" : "auto";
            getPreferences(MODE_PRIVATE).edit().putString("units", units).apply(); unitsButton.setText(unitsLabel()); if (lastFrame != null) render(lastFrame);
        });
        TextView connectionLabel = text("Connection", 14, TEXT, true); connectionLabel.setPadding(0, dp(20), 0, dp(8)); drawer.addView(connectionLabel);
        Button changeConnection = button("Switch Wired / Wireless"); drawer.addView(changeConnection, new LinearLayout.LayoutParams(-1, dp(46)));
        changeConnection.setOnClickListener(v -> { if (client != null) { client.stop(); client = null; } toggleDrawer(false); showConnectionChoice(); });
        TextView footer = text("KimDog Controller · Tablet dashboard", 11, MUTED, false); LinearLayout.LayoutParams footerParams = new LinearLayout.LayoutParams(-1, -2); footerParams.topMargin = dp(24); drawer.addView(footer, footerParams);
    }

    private void toggleDrawer(boolean open) {
        if (drawer == null || drawerScrim == null) return;
        drawer.setVisibility(open ? View.VISIBLE : View.GONE); drawerScrim.setVisibility(open ? View.VISIBLE : View.GONE);
        if (open) drawer.bringToFront();
    }

    private String unitsLabel() {
        return units.equals("imperial") ? "Miles and mph" : units.equals("metric") ? "Kilometres and km/h" : "Automatic by game";
    }

    private static String trimSlash(String value) {
        String result = value;
        while (result.endsWith("/")) result = result.substring(0, result.length() - 1);
        return result;
    }

    private JSONObject accountRequest(String path, boolean post) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(serverBaseUrl + path).openConnection();
        try {
            connection.setConnectTimeout(4000); connection.setReadTimeout(7000); connection.setUseCaches(false);
            connection.setRequestMethod(post ? "POST" : "GET");
            if (post) { connection.setDoOutput(true); connection.setRequestProperty("Content-Type", "application/json"); try (java.io.OutputStream out = connection.getOutputStream()) { out.write("{}".getBytes(StandardCharsets.UTF_8)); } }
            int code = connection.getResponseCode();
            if (code == 204) return new JSONObject();
            java.io.InputStream stream = code >= 400 ? connection.getErrorStream() : connection.getInputStream();
            try (java.io.InputStream input = stream; java.io.ByteArrayOutputStream output = new java.io.ByteArrayOutputStream()) {
                byte[] buffer = new byte[2048]; int count; while ((count = input.read(buffer)) >= 0) output.write(buffer, 0, count);
                String body = output.toString("UTF-8");
                if (code >= 400) throw new java.io.IOException("Account request failed (" + code + "): " + body);
                return body.isEmpty() || body.equals("null") ? null : new JSONObject(body);
            }
        } finally { connection.disconnect(); }
    }

    private void refreshAccountProfile() {
        if (serverBaseUrl.isEmpty()) return;
        Thread worker = new Thread(() -> {
            try {
                JSONObject profile = accountRequest("/api/account/profile", false);
                main.post(() -> applyAccountProfile(profile == null || profile.isNull("name") ? null : profile));
            } catch (Exception error) { main.post(() -> { if (accountStatus != null) accountStatus.setText("Desktop account unavailable"); }); }
        }, "kimdog-tablet-account"); worker.setDaemon(true); worker.start();
    }

    private void applyAccountProfile(JSONObject profile) {
        if (accountName == null) return;
        accountSignedIn = profile != null;
        accountName.setText(accountSignedIn ? profile.optString("name", "KimDog account") : "KimDog account");
        accountAction.setText(accountSignedIn ? "Sign out on this PC" : "Sign in with KimDog");
        if (accountStatus != null) accountStatus.setText(accountSignedIn ? "Signed in on this PC" : "Use the same account as the desktop app");
        accountAvatar.setImageResource(R.mipmap.ic_launcher);
        if (accountSignedIn) {
            String picture = profile.optString("picture", "");
            String prefix = "data:image/png;base64,";
            if (picture.startsWith(prefix)) {
                try { byte[] bytes = android.util.Base64.decode(picture.substring(prefix.length()), android.util.Base64.DEFAULT); Bitmap bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.length); if (bitmap != null) accountAvatar.setImageBitmap(bitmap); } catch (IllegalArgumentException ignored) { }
            }
        }
    }

    private void startAccountSignIn() {
        if (serverBaseUrl.isEmpty()) return;
        if (accountStatus != null) accountStatus.setText("Starting KimDog account sign-in…");
        Thread worker = new Thread(() -> {
            try {
                JSONObject challenge = accountRequest("/api/account/sign-in/start", true);
                accountChallenge = challenge;
                String code = challenge.optString("userCode", ""); String approval = challenge.optString("verificationUrl", "https://kimdog-logistics.com/controller/link");
                main.post(() -> new AlertDialog.Builder(this).setTitle("Link your KimDog account")
                        .setMessage("Approve this tablet sign-in using your KimDog account.\n\nCode: " + code)
                        .setPositiveButton("Open approval page", (dialog, which) -> { try { startActivity(new Intent(Intent.ACTION_VIEW, android.net.Uri.parse(approval))); } catch (Exception ignored) { } })
                        .setNegativeButton("Cancel", (dialog, which) -> cancelAccountSignIn()).show());
                pollAccountSignIn(challenge.optLong("interval", 5), challenge.optLong("expiresIn", 300));
            } catch (Exception error) { main.post(() -> { if (accountStatus != null) accountStatus.setText("Could not start sign-in. Connect the tablet to the desktop first."); }); }
        }, "kimdog-account-signin"); worker.setDaemon(true); worker.start();
    }

    private void pollAccountSignIn(long intervalSeconds, long expiresSeconds) {
        long deadline = System.currentTimeMillis() + expiresSeconds * 1000L;
        while (System.currentTimeMillis() < deadline && accountChallenge != null) {
            try {
                Thread.sleep(Math.max(2, intervalSeconds) * 1000L);
                JSONObject result = accountRequest("/api/account/sign-in/poll", true);
                String status = result.optString("status", "pending");
                if (status.equals("approved")) { JSONObject profile = result.optJSONObject("profile"); main.post(() -> applyAccountProfile(profile)); accountChallenge = null; return; }
                if (status.equals("slow_down")) intervalSeconds = result.optLong("interval", intervalSeconds + 5);
                if (status.equals("denied") || status.equals("expired")) { accountChallenge = null; main.post(() -> { if (accountStatus != null) accountStatus.setText("Sign-in " + status + ". Try again when ready."); }); return; }
            } catch (InterruptedException stop) { Thread.currentThread().interrupt(); return; }
            catch (Exception error) { main.post(() -> { if (accountStatus != null) accountStatus.setText("Waiting for account approval…"); }); }
        }
        accountChallenge = null; main.post(() -> { if (accountStatus != null) accountStatus.setText("Sign-in request expired. Try again."); });
    }

    private void cancelAccountSignIn() {
        accountChallenge = null;
        Thread worker = new Thread(() -> { try { accountRequest("/api/account/sign-in/cancel", true); } catch (Exception ignored) { } }, "kimdog-account-cancel"); worker.setDaemon(true); worker.start();
    }

    private void signOutAccount() {
        Thread worker = new Thread(() -> {
            try { accountRequest("/api/account/sign-out", true); main.post(() -> applyAccountProfile(null)); }
            catch (Exception error) { main.post(() -> { if (accountStatus != null) accountStatus.setText("Could not sign out on the PC"); }); }
        }, "kimdog-account-signout"); worker.setDaemon(true); worker.start();
    }

    private void startClient(String url) {
        if (url == null || url.trim().isEmpty()) { showConnectionChoice(); return; }
        if (client != null) client.stop();
        serverBaseUrl = trimSlash(url.trim());
        client = new TelemetryClient(serverBaseUrl, this); client.start();
        if (connection != null) { connection.setText("Connecting…"); connection.setTextColor(MUTED); }
        loadArtworkManifest(serverBaseUrl);
        refreshAccountProfile();
    }

    private void loadArtworkManifest(String baseUrl) {
        Thread worker = new Thread(() -> {
            HttpURLConnection connection = null;
            try {
                connection = (HttpURLConnection) new URL(baseUrl + "/game-artwork.json").openConnection();
                connection.setConnectTimeout(2500); connection.setReadTimeout(3500); connection.setUseCaches(true);
                try (java.io.InputStream input = connection.getInputStream(); java.io.ByteArrayOutputStream output = new java.io.ByteArrayOutputStream()) {
                    byte[] buffer = new byte[4096]; int count;
                    while ((count = input.read(buffer)) >= 0) output.write(buffer, 0, count);
                    JSONObject manifest = new JSONObject(output.toString("UTF-8"));
                    java.util.Iterator<String> keys = manifest.keys();
                    while (keys.hasNext()) {
                        String name = keys.next(); JSONObject entry = manifest.optJSONObject(name);
                        if (entry != null) { String source = entry.optString("source", ""); if (!source.isEmpty()) artworkUrls.put(normalize(name), source); }
                    }
                }
                main.post(() -> { if (lastFrame != null) loadGameArtwork(lastFrame.game); });
            } catch (Exception ignored) {
                // Keep the KimDog app mark as the artwork fallback if the artwork manifest is unavailable.
            } finally { if (connection != null) connection.disconnect(); }
        }, "kimdog-artwork-manifest"); worker.setDaemon(true); worker.start();
    }

    private void loadGameArtwork(String game) {
        if (gameArtwork == null) return;
        if (game == null || game.trim().isEmpty()) {
            shownArtworkGame = ""; gameArtwork.setImageResource(R.mipmap.ic_launcher); return;
        }
        String normalized = normalize(game);
        if (normalized.equals(shownArtworkGame) && (artworkCache.containsKey(normalized) || artworkRequested.contains(normalized))) return;
        Bitmap cached = artworkCache.get(normalized);
        if (cached != null) { shownArtworkGame = normalized; gameArtwork.setImageBitmap(cached); return; }
        String source = artworkUrls.get(normalized);
        if (source == null) {
            for (Map.Entry<String, String> item : artworkUrls.entrySet()) {
                if (normalized.contains(item.getKey()) || item.getKey().contains(normalized)) { source = item.getValue(); break; }
            }
        }
        if (source == null || !artworkRequested.add(normalized)) return;
        shownArtworkGame = normalized;
        gameArtwork.setImageResource(R.mipmap.ic_launcher);
        final String imageUrl = source;
        Thread worker = new Thread(() -> {
            HttpURLConnection connection = null;
            try {
                connection = (HttpURLConnection) new URL(imageUrl).openConnection();
                connection.setConnectTimeout(4000); connection.setReadTimeout(5000); connection.setUseCaches(true);
                try (java.io.InputStream input = connection.getInputStream()) {
                    Bitmap image = BitmapFactory.decodeStream(input);
                    if (image != null) {
                        artworkCache.put(normalized, image);
                        main.post(() -> { if (normalized.equals(shownArtworkGame) && gameArtwork != null) gameArtwork.setImageBitmap(image); });
                    }
                }
            } catch (Exception ignored) { artworkRequested.remove(normalized); }
            finally { if (connection != null) connection.disconnect(); }
        }, "kimdog-game-artwork"); worker.setDaemon(true); worker.start();
    }

    private static String normalize(String value) { return value.toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9]", ""); }

    @Override public void onFrame(TelemetryFrame frame) {
        queuedFrame = frame;
        if (frameRenderScheduled.compareAndSet(false, true)) {
            main.post(() -> Choreographer.getInstance().postFrameCallback(telemetryFrameCallback));
        }
    }

    private void renderQueuedFrame() {
        TelemetryFrame frame = queuedFrame;
        frameRenderScheduled.set(false);
        if (frame == null || isFinishing()) return;
        lastFrame = frame;
        render(frame);
        if (connection != null) { setTextIfChanged(connection, "PC Connected (" + selectedMode + ")"); if (connection.getCurrentTextColor() != GREEN) connection.setTextColor(GREEN); }
        if (queuedFrame != frame && frameRenderScheduled.compareAndSet(false, true)) {
            Choreographer.getInstance().postFrameCallback(telemetryFrameCallback);
        }
    }

    @Override public boolean wantsAllTelemetry() { return showMore; }

    @Override public void onConnectionState(String message, boolean connected) {
        main.post(() -> {
            if (connected) {
                if (dashboardRoot != null) setContentView(dashboardRoot);
                if (connection != null) { connection.setText("PC Connected (" + selectedMode + ")"); connection.setTextColor(GREEN); }
                if (lastFrame != null) render(lastFrame);
            } else {
                showDisconnected(message);
            }
        });
    }

    private void render(TelemetryFrame frame) {
        if (frame == null) return;
        boolean hasGame = frame.game != null && !frame.game.trim().isEmpty();
        String game = hasGame ? prettyGame(frame.game) : "Waiting for a game";
        setTextIfChanged(gameName, game);
        loadGameArtwork(frame.game);
        setTextIfChanged(gameNote, frame.feedConnected ? "Live telemetry · updating in real time" : hasGame ? "Last telemetry retained · " + frame.note : "PC connected · start a supported game to see telemetry.");
        boolean imperial = isImperial(frame.game);
        double speed = frame.speedKmh;
        if (Double.isFinite(speed)) speed = imperial ? speed * 0.6213711922 : speed;
        setTextIfChanged(heroSpeed, fmt(speed, 0)); setTextIfChanged(heroUnit, imperial ? "mph" : "km/h");

        rpmMetric.set(fmt(frame.rpm, 0), "RPM");
        speedMetric.set(fmt(speed, 0), imperial ? "mph" : "km/h");
        gearMetric.set(frame.gear == Integer.MIN_VALUE ? "—" : gearText(frame.gear), "");
        maxRpmMetric.set(fmt(frame.maxRpm, 0), "RPM");
        rpmMetric.setRedline(frame.feedConnected && Double.isFinite(frame.rpm) && Double.isFinite(frame.maxRpm) && frame.maxRpm > 0 && frame.rpm >= frame.maxRpm * 0.9);
        throttleInput.update(frame.throttle); brakeInput.update(frame.brake); clutchInput.update(frame.clutch); steeringInput.update(frame.steering);
        long now = android.os.SystemClock.uptimeMillis();
        renderChannels(frame, game, now);
        setTextIfChanged(lastUpdate, "Updated just now");
    }

    private void renderChannels(TelemetryFrame frame, String game, long now) {
        List<ChannelRow> summary = new ArrayList<>(10);
        summary.add(new ChannelRow("summary:feed", "Feed state", frame.feedState, ""));
        summary.add(new ChannelRow("summary:game", "Game", game, ""));
        for (Map.Entry<String, Double> entry : frame.extra.entrySet()) {
            if (isPriority(entry.getKey())) summary.add(new ChannelRow("summary:extra:" + entry.getKey(), prettyLabel(entry.getKey()), fmt(entry.getValue(), 2), ""));
        }
        for (TelemetryFrame.Channel channel : frame.nativeChannels) {
            if (isPriority(channel.label)) summary.add(new ChannelRow("summary:native:" + channel.id, channel.label, fmt(channel.value, 2), channel.unit));
        }
        applyChannelRows(channelGrid, summary, "summary:");

        if (!showMore) {
            if (!lastDetailsStructure.isEmpty()) {
                extraGrid.removeAllViews();
                channelValueViews.keySet().removeIf(key -> key.startsWith("details:"));
                lastDetailsStructure = "";
            }
            return;
        }
        if (now - lastDetailRenderAt < 100) return;

        List<ChannelRow> details = new ArrayList<>(frame.extra.size() + frame.nativeChannels.size() + frame.metadata.size());
        for (Map.Entry<String, Double> entry : frame.extra.entrySet()) {
            details.add(new ChannelRow("details:extra:" + entry.getKey(), prettyLabel(entry.getKey()), fmt(entry.getValue(), 3), ""));
        }
        for (TelemetryFrame.Channel channel : frame.nativeChannels) {
            details.add(new ChannelRow("details:native:" + channel.id, channel.label, fmt(channel.value, 3), channel.unit));
        }
        for (Map.Entry<String, String> entry : frame.metadata.entrySet()) {
            details.add(new ChannelRow("details:metadata:" + entry.getKey(), prettyLabel(entry.getKey()), entry.getValue(), ""));
        }
        applyChannelRows(extraGrid, details, "details:");
        lastDetailRenderAt = now;
    }

    private void applyChannelRows(LinearLayout container, List<ChannelRow> rows, String prefix) {
        StringBuilder signature = new StringBuilder(rows.size() * 24);
        for (ChannelRow row : rows) signature.append(row.key).append('\u001f').append(row.label).append('\u001e');
        String structure = signature.toString();
        String previous = prefix.equals("summary:") ? lastSummaryStructure : lastDetailsStructure;
        if (!structure.equals(previous)) {
            container.removeAllViews();
            channelValueViews.keySet().removeIf(key -> key.startsWith(prefix));
            for (ChannelRow row : rows) addChannelRow(container, row);
            if (prefix.equals("summary:")) lastSummaryStructure = structure;
            else lastDetailsStructure = structure;
        }
        for (ChannelRow row : rows) {
            TextView value = channelValueViews.get(row.key);
            if (value != null) setTextIfChanged(value, row.displayValue());
        }
    }

    private void addChannelRow(LinearLayout container, ChannelRow row) {
        LinearLayout t = tile(); t.setOrientation(LinearLayout.VERTICAL); t.addView(text(row.label, 11, MUTED, false));
        TextView val = text(row.displayValue(), 15, TEXT, true);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.topMargin = dp(6); t.addView(val, p); container.addView(t);
        channelValueViews.put(row.key, val);
    }

    private static final class ChannelRow {
        final String key; final String label; final String value; final String unit;
        ChannelRow(String key, String label, String value, String unit) { this.key = key; this.label = label; this.value = value; this.unit = unit; }
        String displayValue() { return value + (unit == null || unit.isEmpty() ? "" : " " + unit); }
    }

    private static void setTextIfChanged(TextView view, String value) { if (view != null && !value.contentEquals(view.getText())) view.setText(value); }

    private final class MetricTile {
        final LinearLayout root = tile();
        final TextView value;
        final TextView unit;
        MetricTile(String label) {
            root.setOrientation(LinearLayout.VERTICAL); root.addView(text(label, 11, MUTED, false));
            LinearLayout line = new LinearLayout(MainActivity.this); line.setGravity(Gravity.BOTTOM);
            value = text("—", 23, TEXT, true); line.addView(value);
            unit = text("", 10, MUTED, false); LinearLayout.LayoutParams up = new LinearLayout.LayoutParams(-2, -2); up.leftMargin = dp(4); up.bottomMargin = dp(3); line.addView(unit, up);
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.topMargin = dp(10); root.addView(line, p);
        }
        void set(String number, String suffix) { setTextIfChanged(value, number); setTextIfChanged(unit, suffix); unit.setVisibility(suffix.isEmpty() ? View.GONE : View.VISIBLE); }
        void setRedline(boolean active) {
            if (redlining == active) return;
            redlining = active;
            if (active) {
                root.setBackground(round(PANEL, Color.rgb(255, 62, 72), 12));
                redlineAnimator = android.animation.ValueAnimator.ofArgb(TEXT, Color.rgb(255, 48, 62));
                redlineAnimator.setDuration(320); redlineAnimator.setRepeatCount(android.animation.ValueAnimator.INFINITE); redlineAnimator.setRepeatMode(android.animation.ValueAnimator.REVERSE);
                redlineAnimator.addUpdateListener(animator -> value.setTextColor((Integer) animator.getAnimatedValue())); redlineAnimator.start();
            } else {
                if (redlineAnimator != null) { redlineAnimator.cancel(); redlineAnimator = null; }
                value.setTextColor(TEXT); root.setBackground(round(TILE, BORDER, 12));
            }
        }
        private boolean redlining;
    }

    private final class InputTile {
        final LinearLayout root = tile();
        final TextView value;
        final ProgressBar bar;
        InputTile(String label) {
            root.setOrientation(LinearLayout.VERTICAL); root.addView(text(label, 12, MUTED, false));
            value = text("—", 22, TEXT, true); LinearLayout.LayoutParams valueParams = new LinearLayout.LayoutParams(-1, -2); valueParams.topMargin = dp(9); root.addView(value, valueParams);
            bar = new ProgressBar(MainActivity.this, null, android.R.attr.progressBarStyleHorizontal); bar.setMax(1000);
            bar.setProgressTintList(android.content.res.ColorStateList.valueOf(BLUE)); bar.setProgressBackgroundTintList(android.content.res.ColorStateList.valueOf(BORDER));
            LinearLayout.LayoutParams barParams = new LinearLayout.LayoutParams(-1, dp(6)); barParams.topMargin = dp(7); root.addView(bar, barParams);
        }
        void update(Double input) {
            setTextIfChanged(value, input == null ? "—" : fmt(input * 100, 0) + "%");
            int next = input == null ? 0 : (int) Math.round(clamp(input) * 1000);
            if (bar.getProgress() != next) bar.setProgress(next, false);
        }
    }

    private LinearLayout grid(LinearLayout parent) {
        LinearLayout container = new LinearLayout(this); container.setOrientation(LinearLayout.HORIZONTAL); container.setGravity(Gravity.TOP); container.setBaselineAligned(false);
        container.setPadding(0, dp(12), 0, 0); parent.addView(container); return container;
    }
    private LinearLayout card(LinearLayout parent) {
        LinearLayout c = new LinearLayout(this); c.setOrientation(LinearLayout.VERTICAL); c.setPadding(dp(15), dp(15), dp(15), dp(15)); c.setBackground(round(PANEL, BORDER, 18));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.topMargin = dp(12); parent.addView(c, p); return c;
    }
    private LinearLayout tile() {
        LinearLayout t = new LinearLayout(this); t.setPadding(dp(12), dp(12), dp(12), dp(12)); t.setBackground(round(TILE, BORDER, 12));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -1, 1); p.setMargins(dp(3), dp(3), dp(3), dp(3)); t.setLayoutParams(p); return t;
    }
    private Button button(String label) {
        Button b = new Button(this); b.setText(label); b.setAllCaps(false); b.setTextColor(TEXT); b.setTextSize(13); b.setBackground(round(Color.rgb(45, 70, 117), Color.rgb(76, 117, 185), 12)); return b;
    }
    private TextView text(String value, int size, int color, boolean bold) {
        TextView t = new TextView(this); t.setText(value); t.setTextSize(size); t.setTextColor(color); if (bold) t.setTypeface(Typeface.DEFAULT, Typeface.BOLD); return t;
    }
    private GradientDrawable round(int color, int stroke, int radius) {
        GradientDrawable d = new GradientDrawable(); d.setColor(color); d.setCornerRadius(dp(radius)); d.setStroke(dp(1), stroke); return d;
    }
    private int dp(float value) { return Math.round(value * getResources().getDisplayMetrics().density); }
    private static String fmt(double value, int decimals) {
        if (!Double.isFinite(value)) return "—";
        NumberFormat f = NUMBER_FORMAT.get(); f.setMaximumFractionDigits(decimals); f.setMinimumFractionDigits(0); return f.format(value);
    }
    private static String fmt(Double value, int decimals) { return value == null ? "—" : fmt(value.doubleValue(), decimals); }
    private static double clamp(double v) { return Math.max(0, Math.min(1, v)); }
    private String ageText() { return "just now"; }
    private boolean isImperial(String game) { return units.equals("imperial") || (units.equals("auto") && game != null && (game.toLowerCase(Locale.ROOT).contains("truck") || game.toLowerCase(Locale.ROOT).contains("american"))); }
    private static String gearText(int gear) { return gear < 0 ? "R" : gear == 0 ? "N" : String.valueOf(gear); }
    private static String prettyGame(String id) { String value = id.replace('_', ' ').replace('-', ' '); StringBuilder out = new StringBuilder(); for (String word : value.split(" ")) { if (!word.isEmpty()) { if (out.length() > 0) out.append(' '); out.append(Character.toUpperCase(word.charAt(0))).append(word.substring(1)); } } return out.toString(); }
    private static String prettyLabel(String id) { return id.replace('_', ' ').replace('-', ' '); }
    private static boolean isPriority(String label) { String s = label.toLowerCase(Locale.ROOT); return s.contains("time") || s.contains("lap") || s.contains("stage") || s.contains("fuel") || s.contains("damage") || s.contains("flag") || s.contains("position") || s.contains("weather"); }

    @Override protected void onDestroy() { if (client != null) client.stop(); if (redlineAnimator != null) redlineAnimator.cancel(); Choreographer.getInstance().removeFrameCallback(telemetryFrameCallback); main.removeCallbacks(refreshAge); super.onDestroy(); }

}
