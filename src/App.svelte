<script lang="ts">
  import { applyAppearance, setThemes, type CustomTheme } from "./lib/appearance";
  import { notify } from "./lib/notifications.svelte";
  import { privacy } from "./lib/privacy.svelte";
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import TelemetrySetupNotice from "./lib/components/TelemetrySetupNotice.svelte";
  import TitleBar from "./lib/components/TitleBar.svelte";
  import SetupPage from "./lib/pages/SetupPage.svelte";
  import DebugPage from "./lib/pages/DebugPage.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import SectionNav from "./lib/components/SectionNav.svelte";
  import Spinner from "./lib/components/Spinner.svelte";
  import DeviceToasts from "./lib/components/DeviceToasts.svelte";
  import HeatWarning from "./lib/components/HeatWarning.svelte";
  import QuickSearch from "./lib/components/QuickSearch.svelte";
  import { sectionOf } from "./lib/sections";
  import OverviewPage from "./lib/pages/OverviewPage.svelte";
  import WheelbasePage from "./lib/pages/WheelbasePage.svelte";
  import DevicesPage from "./lib/pages/DevicesPage.svelte";
  import HandbrakePage from "./lib/pages/HandbrakePage.svelte";
  import ShifterPage from "./lib/pages/ShifterPage.svelte";
  import StalksPage from "./lib/pages/StalksPage.svelte";
  import PedalsPage from "./lib/pages/PedalsPage.svelte";
  import MappingPage from "./lib/pages/MappingPage.svelte";
  import ProfilesPage from "./lib/pages/ProfilesPage.svelte";
  import SharePage from "./lib/pages/SharePage.svelte";
  import SteeringWheelPage from "./lib/pages/SteeringWheelPage.svelte";
  import AmbientPage from "./lib/pages/AmbientPage.svelte";
  import GameTelemetryPage from "./lib/pages/GameTelemetryPage.svelte";
  import GamesPage from "./lib/pages/GamesPage.svelte";
  import HistoryPage from "./lib/pages/HistoryPage.svelte";
  import SettingsPage from "./lib/pages/SettingsPage.svelte";
  import StatusStrip from "./lib/components/StatusStrip.svelte";
  import DeviceDock from "./lib/components/DeviceDock.svelte";
  import UpdateNotice from "./lib/components/UpdateNotice.svelte";
  import WhatsNew from "./lib/components/WhatsNew.svelte";
  import BootScreen from "./lib/components/BootScreen.svelte";
  import ShutdownScreen, { type ShutdownProgress } from "./lib/components/ShutdownScreen.svelte";
  import { rest, ui } from "./lib/ui.svelte";

  type NavItem = { id: string; label: string; icon: string; section?: string | null };
  type Preferences = { compact_sidebar: boolean; privacy_mode: boolean; developer_mode: boolean; compact_density: boolean; performance_mode: boolean; theme: string; accent: string; text_weight: string; font: string };
  type AppInfo = { name: string; version: string; stage: string; platform: string; safe_mode: boolean };

  let currentPage = $state("overview");
  let search = $state<QuickSearch>();
  const section = $derived(sectionOf(currentPage));
  let navItems = $state<NavItem[]>([]);
  let appInfo = $state<AppInfo | null>(null);
  let developerMode = $state(false);
  type Setup = { accepted:boolean; complete:boolean; update_channel:"early_access"|"stable"; error:string|null };
  let setup = $state<Setup | null>(null);
  let reviewing = $state(false);
  let phase = $state<"loading"|"setup"|"ready"|"error">("loading");
  // The boot screen starts its checks once the shell's settings are in.
  let booting = $state(false);
  let startupError = $state("");

  let customTitleBar = $state(false);
  let shutdown = $state<ShutdownProgress | null>(null);
  onMount(() => {
    void getCurrentWindow().isDecorated().then((decorated) => {
      customTitleBar = !decorated;
    }).catch(() => {});
    const subscription = listen<ShutdownProgress>("shutdown-progress", ({ payload }) => {
      shutdown = payload;
    });
    void subscription.then(initialize).catch((reason) => {
      startupError = String(reason);
      phase = "error";
    });
    const home = listen("open-home", () => navigate("overview"));
    // In the tray nothing is drawn, so no page keeps reading the hardware for itself.
    const tray = listen<boolean>("window-hidden", ({ payload }) => { ui.hidden = payload; rest(); });
    const woken = () => { ui.hidden = false; rest(); };
    window.addEventListener("focus", woken);
    return () => {
      window.removeEventListener("focus", woken);
      for (const listener of [subscription, home, tray]) void listener.then((stop) => stop(), () => {});
    };
  });

  async function initialize() {
    phase = "loading";
    startupError = "";
    try {
      [appInfo, setup] = await Promise.all([
        invoke<AppInfo>("get_app_info"),
        invoke<Setup>("get_setup"),
      ]);
      if (appInfo.safe_mode) {
        const [nav, prefs] = await loadShell();
        navItems = nav;
        applyPreferences(prefs);
        enterRig();
        return;
      }
      if (!setup.complete) { phase = "setup"; return; }
      await startRuntime();
    } catch (reason) {
      startupError = String(reason);
      phase = "error";
    }
  }

  function loadShell() {
    return Promise.all([
      invoke<NavItem[]>("get_navigation"),
      invoke<Preferences>("get_application_settings"),
    ]);
  }

  // The account's copy may be newer. Never waited for: this PC's copy is in use meanwhile.
  function syncPreferences() {
    void invoke<{ preferences: Preferences }>("sync_settings").then((result) => applyPreferences(result.preferences)).catch(() => {});
  }

  // Settings files go to the account too. Say so only when something is wanted of you.
  let cloudSeen = "";
  function syncFiles() {
    void invoke<{ status: string; message: string }>("cloud_sync", { keep: null }).then(({ status, message }) => {
      if (status === cloudSeen) return;
      cloudSeen = status;
      if (status === "conflict" || status === "restart") notify({ id: "cloud-sync", icon: "cloud", title: "Cloud Sync", text: message, page: "settings" });
    }).catch(() => {});
  }
  $effect(() => {
    // Drives go to the account too, less often. Offline, they wait for next time.
    const syncDrives = () => void invoke("sync_drive_history").catch(() => {});
    syncFiles();
    syncDrives();
    const timer = setInterval(syncFiles, 60_000);
    const drives = setInterval(syncDrives, 5 * 60_000);
    return () => { clearInterval(timer); clearInterval(drives); };
  });

  function applyPreferences(prefs: Preferences) {
    privacy.enabled = prefs.privacy_mode;
    developerMode = prefs.developer_mode;
    ui.compactDensity = prefs.compact_density;
    ui.compactSidebar = prefs.compact_sidebar;
    ui.performanceMode = prefs.performance_mode;
    applyAppearance(prefs.theme, prefs.accent, prefs.text_weight, prefs.font);
    void invoke<CustomTheme[]>("get_themes").then(setThemes).catch(() => {});
  }

  // A paired phone or tablet can change the look too.
  $effect(() => {
    const changed = listen("settings-changed", () => void invoke<Preferences>("get_application_settings").then(applyPreferences).catch(() => {}));
    return () => void changed.then((stop) => stop());
  });

  // Web page habits that make no sense in a desktop app. Reload stays available in development.
  function browserMenu(event: MouseEvent) {
    if (!(event.target as HTMLElement).closest("input, textarea")) event.preventDefault();
  }

  // Ctrl+K searches; Ctrl+1 to Ctrl+9 follow the sidebar order; Ctrl+, opens Settings.
  function shortcut(event: KeyboardEvent) {
    const key = event.key.toLowerCase();
    if (import.meta.env.PROD && (key === "f5" || (event.ctrlKey && ["r", "p", "f", "g"].includes(key)))) event.preventDefault();
    if (phase !== "ready" || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    if (document.querySelector("dialog[open]")) return;
    if (key === "k") {
      event.preventDefault();
      void search?.open();
      return;
    }
    const target = event.key === "," ? "settings"
      : /^[1-9]$/.test(event.key) ? navItems.filter((item) => item.section !== "footer")[Number(event.key) - 1]?.id
      : undefined;
    if (!target) return;
    event.preventDefault();
    navigate(target);
  }

  async function startRuntime() {
    booting = false;
    phase = "loading";
    try {
      if (appInfo?.safe_mode) {
        reviewing = false;
        enterRig();
        return;
      }
      const [nav, prefs] = await loadShell();
      navItems = nav;
      applyPreferences(prefs);
      syncPreferences();
      reviewing = false;
      booting = true;
    } catch (reason) {
      startupError = String(reason);
      phase = "error";
    }
  }

  function bootFailed(reason: string) {
    startupError = reason;
    phase = "error";
  }

  // The app always opens on Home.
  function enterRig() {
    currentPage = "overview";
    booting = false;
    // Setup may have changed while the workers started.
    if (!appInfo?.safe_mode) void invoke<Setup>("get_setup").then((next) => (setup = next), () => {});
    phase = "ready";
  }

  function reviewSetup() {
    reviewing = true;
    phase = "setup";
  }

  $effect(() => {
    if (phase === "ready" || phase === "setup") {
      void invoke("set_discord_page", { page: phase === "ready" ? currentPage : "setup" }).catch(() => {});
    }
  });

  function navigate(id: string) {
    if (id === "debug" && !developerMode) return;
    currentPage = id;
  }
</script>

<svelte:window onkeydown={shortcut} oncontextmenu={browserMenu} />

<div class="app-window">
  {#if customTitleBar}<TitleBar info={appInfo} page={phase === "ready" ? navItems.find((item) => item.id === currentPage)?.label : undefined} onSearch={phase === "ready" ? () => void search?.open() : undefined} onNavigate={phase === "ready" ? navigate : undefined} />{/if}
  <div class="app-body">
{#if shutdown}
  <ShutdownScreen progress={shutdown} />
{:else if phase === "setup" && setup}
  <SetupPage {setup} {reviewing} onFinish={startRuntime} onCancel={() => { reviewing = false; phase = "ready"; }} />
{:else if phase === "error"}
  <div class="boot">
    <div class="boot-card">
      <img class="logo" src="/kimdog.png" alt="" />
      <div class="subtitle">KimDog Controller</div>
      <p role="alert">{privacy.text(startupError)}</p>
      <button class="retry" onclick={initialize}>Retry Startup</button>
    </div>
  </div>
{:else if phase !== "ready"}
  <BootScreen active={booting} version={appInfo?.version ?? ""} onEnter={enterRig} onFail={bootFailed} />
{:else}
  {#if !appInfo?.safe_mode}<TelemetrySetupNotice onGames={() => navigate("games")} />{/if}
  {#if !appInfo?.safe_mode}<UpdateNotice onDetails={() => navigate("settings")} />{/if}
  {#if appInfo}<WhatsNew version={appInfo.version} />{/if}
  <div class="shell">
    <Sidebar
      items={navItems.filter((item) => item.id !== "debug" || developerMode)}
      {currentPage}
      onNavigate={navigate}
    />

    <div class="stage">
    {#key currentPage}<div class="veil" aria-hidden="true"><Spinner size={38} /></div>{/key}
    <main class="content" class:compact={ui.compactDensity}>
      {#if section?.style === "tabs"}
        {#key section.id}<SectionNav {section} items={navItems} {currentPage} onNavigate={navigate} />{/key}
      {/if}
      {#if appInfo?.safe_mode}
        <p class="safe-mode" role="status">Safe Mode · Hardware, input and telemetry are disabled. Relaunch without <code>--safe-mode</code> to use your rig.</p>
      {/if}
      {#if ui.hidden}
        <!-- The window is in the tray. -->
      {:else if currentPage === "overview"}
        <OverviewPage onNavigate={navigate} />
      {:else if currentPage === "devices"}
        <DevicesPage safeMode={appInfo?.safe_mode ?? false} onNavigate={navigate} />
      {:else if currentPage === "wheelbase"}
        <WheelbasePage />
      {:else if currentPage === "handbrake"}
        <HandbrakePage platform={appInfo?.platform} />
      {:else if currentPage === "shifter"}
        <ShifterPage platform={appInfo?.platform} />
      {:else if currentPage === "pedals"}
        <PedalsPage platform={appInfo?.platform} />
      {:else if currentPage === "mapping"}
        <MappingPage platform={appInfo?.platform} />
      {:else if currentPage === "share"}
        <SharePage />
      {:else if currentPage === "stalks"}
        <StalksPage />
      {:else if currentPage === "profiles"}
        <ProfilesPage />
      {:else if currentPage === "steering-wheel"}
        <SteeringWheelPage />
      {:else if currentPage === "ambient"}
        <AmbientPage hardwareAvailable={appInfo?.platform === "Windows"} />
      {:else if currentPage === "games"}
        <GamesPage windows={appInfo?.platform === "Windows"} onNavigate={navigate} />
      {:else if currentPage === "game-telemetry"}
        <GameTelemetryPage onGames={() => navigate("games")} />
      {:else if currentPage === "history"}
        <HistoryPage />
      {:else if currentPage === "debug" && developerMode}
        <DebugPage />
      {:else if currentPage === "settings"}
        <SettingsPage onPreferences={applyPreferences} onRunSetup={reviewSetup} />
      {/if}
    </main>
    </div>
  </div>
  <QuickSearch bind:this={search} pages={navItems.filter((item) => item.id !== "debug" || developerMode)} onNavigate={navigate} />
  {#if !appInfo?.safe_mode}<DeviceToasts />{/if}
  {#if !appInfo?.safe_mode}<HeatWarning onNavigate={navigate} />{/if}
  {#if !appInfo?.safe_mode}
    <DeviceDock page={currentPage} onNavigate={navigate} />
    <StatusStrip onNavigate={navigate} />
  {/if}
{/if}
  </div>
</div>

<style>
  .safe-mode {
    padding: 9px 16px;
    border-bottom: 1px solid var(--kmd-stroke);
    color: var(--kmd-warning);
    background: var(--kmd-surface);
  }

  .app-window { display: flex; flex-direction: column; height: 100%; }
  .app-body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .boot {
    height: 100%;
    overflow: auto;
    display: grid;
    place-items: center;
    background: var(--kmd-canvas);
  }
  .boot-card {
    text-align: center;
    padding: 44px 50px;
    background: var(--panel);
    border: 1px solid var(--kmd-stroke);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow);
  }
  .logo { width: 72px; height: 72px; object-fit: contain; filter: drop-shadow(0 0 12px color-mix(in srgb, var(--kmd-glow) 35%, transparent)); }
  .subtitle {
    font-size: 12px;
    color: var(--kmd-muted);
    letter-spacing: 2px;
    text-transform: uppercase;
    font-weight: 600;
    margin-bottom: 24px;
  }
  .retry {
    margin-top: 16px;
    border: 1px solid var(--kmd-accent);
    border-radius: var(--radius-sm);
    padding: 8px 16px;
    background: var(--kmd-accent);
    color: #ffffff;
    font-weight: 600;
    transition: background 0.15s ease;
  }
  .retry:hover { background: var(--kmd-accent-hover); }
  .boot-card p { color: var(--kmd-muted); font-size: 13px; }
  .shell { display: flex; flex: 1; min-height: 0; width: 100%; overflow: hidden; }
  .stage { position: relative; display: flex; flex: 1; min-width: 0; min-height: 0; }
  /* Clear unless animating, so reduced motion never leaves it covering the page. */
  .veil { position: absolute; inset: 0; z-index: 20; display: grid; place-items: center; pointer-events: none; background: var(--kmd-canvas); opacity: 0; visibility: hidden; animation: veil 0.45s ease; }
  /* Hidden once faded, or its spinner would turn unseen for as long as the page is open. */
  @keyframes veil { 0%, 55% { opacity: 1; visibility: visible; } 99% { visibility: visible; } 100% { opacity: 0; visibility: hidden; } }
  .content { flex: 1; min-width: 0; min-height: 0; overflow-y: auto; overflow-x: hidden; background: radial-gradient(900px 520px at 85% -8%, color-mix(in srgb, var(--kmd-glow) 11%, transparent), transparent 70%), radial-gradient(800px 600px at -10% 105%, rgba(74, 98, 255, 0.07), transparent 70%), var(--kmd-canvas); }
  .content.compact { zoom: 0.88; }
</style>
