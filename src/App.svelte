<script lang="ts">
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
  import OverviewPage from "./lib/pages/OverviewPage.svelte";
  import WheelbasePage from "./lib/pages/WheelbasePage.svelte";
  import DevicesPage from "./lib/pages/DevicesPage.svelte";
  import HandbrakePage from "./lib/pages/HandbrakePage.svelte";
  import ShifterPage from "./lib/pages/ShifterPage.svelte";
  import StalksPage from "./lib/pages/StalksPage.svelte";
  import PedalsPage from "./lib/pages/PedalsPage.svelte";
  import MappingPage from "./lib/pages/MappingPage.svelte";
  import ProfilesPage from "./lib/pages/ProfilesPage.svelte";
  import LedStudioPage from "./lib/pages/LedStudioPage.svelte";
  import AmbientPage from "./lib/pages/AmbientPage.svelte";
  import GameTelemetryPage from "./lib/pages/GameTelemetryPage.svelte";
  import GamesPage from "./lib/pages/GamesPage.svelte";
  import SettingsPage from "./lib/pages/SettingsPage.svelte";
  import PlaceholderPage from "./lib/pages/PlaceholderPage.svelte";

  type NavItem = { id: string; label: string; icon: string; section?: string | null };
  type AppInfo = { name: string; version: string; stage: string; platform: string; safe_mode: boolean };

  let currentPage = $state("overview");
  let navItems = $state<NavItem[]>([]);
  let appInfo = $state<AppInfo | null>(null);
  let collapsed = $state(false);
  let developerMode = $state(false);
  type Setup = { accepted:boolean; complete:boolean; update_channel:"early_access"|"stable"; error:string|null };
  type BootCheck = {id:string;status:"attention"|"idle"|"ready";detail:string};
  const bootSteps = [
    {id:"app",label:"Application settings"}, {id:"devices",label:"Connected devices"},
    {id:"engines",label:"Hardware and telemetry"}, {id:"cloud",label:"Cloud services"},
  ];
  let setup = $state<Setup | null>(null);
  let reviewing = $state(false);
  let phase = $state<"loading"|"setup"|"ready"|"error">("loading");
  let bootReport = $state<Record<string,BootCheck>>({});
  let readyToEnter = $state(false);
  let startupError = $state("");

  let customTitleBar = $state(false);
  let shutdownMessage = $state("");
  onMount(() => {
    void getCurrentWindow().isDecorated().then((decorated) => {
      customTitleBar = !decorated;
    }).catch(() => {});
    const subscription = listen<string>("shutdown-progress", ({ payload }) => {
      shutdownMessage = payload;
    });
    void subscription.then(initialize).catch((reason) => {
      startupError = String(reason);
      phase = "error";
    });
    return () => { void subscription.then((stop) => stop(), () => {}); };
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
        collapsed = prefs.compact_sidebar;
        privacy.enabled = prefs.privacy_mode;
        developerMode = prefs.developer_mode;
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
      invoke<{compact_sidebar:boolean;privacy_mode:boolean;developer_mode:boolean}>("get_application_settings"),
    ]);
  }

  async function startRuntime() {
    phase = "loading";
    try {
      if (appInfo?.safe_mode) {
        reviewing = false;
        enterRig();
        return;
      }
      const [nav, prefs] = await loadShell();
      navItems = nav;
      collapsed = prefs.compact_sidebar;
      privacy.enabled = prefs.privacy_mode;
      developerMode = prefs.developer_mode;
      readyToEnter = false;
      bootReport = {};
      const stop = await listen<BootCheck>("boot-check", ({payload}) => { bootReport[payload.id]=payload; });
      try {
        const checks = await invoke<BootCheck[]>("begin_runtime");
        bootReport = Object.fromEntries(checks.map((check)=>[check.id,check]));
      } finally { stop(); }
      setup = await invoke<Setup>("get_setup");
      reviewing = false;
      readyToEnter = true;
      if (!Object.values(bootReport).some((check)=>check.status === "attention")) {
        await new Promise((resolve) => setTimeout(resolve, 550));
        if (readyToEnter) enterRig();
      }
    } catch (reason) {
      startupError = String(reason);
      phase = "error";
    }
  }

  function enterRig() {
    readyToEnter = false;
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
    if (id !== "debug" || developerMode) currentPage = id;
  }
</script>

<div class="app-window" class:linux={appInfo?.platform === "Linux"}>
  {#if customTitleBar}<TitleBar info={appInfo} onSettings={phase === "ready" ? () => navigate("settings") : undefined} />{/if}
  <div class="app-body">
{#if shutdownMessage}
  <div class="boot">
    <div class="boot-card">
      <img class="logo" src="/kimdog.png" alt="" />
      <div class="subtitle">KimDog Controller</div>
      <h1>Shutting down</h1>
      <p role="status">{shutdownMessage}</p>
    </div>
  </div>
{:else if phase === "setup" && setup}
  <SetupPage {setup} {reviewing} onFinish={startRuntime} onCancel={() => { reviewing = false; phase = "ready"; }} />
{:else if phase !== "ready"}
  <div class="boot">
    <div class="boot-card">
      <img class="logo" src="/kimdog.png" alt="" />
      <div class="subtitle">KimDog Controller</div>
      {#if phase === "error"}
        <p role="alert">{privacy.text(startupError)}</p>
        <button class="retry" onclick={initialize}>Retry startup</button>
      {:else}
        <h1>Starting your rig</h1>
        <div class="boot-checks" aria-live="polite">
          {#each bootSteps as step}
            {@const result = bootReport[step.id]}
            <div class="boot-row" class:attention={result?.status === "attention"}>
              <div><strong>{step.label}</strong><p>{result?.detail ?? "Waiting to check"}</p></div>
              <span>{result?.status === "ready" ? "Ready" : result?.status === "attention" ? "Review" : result?.status === "idle" ? "Idle" : "Pending"}</span>
            </div>
          {/each}
        </div>
        {#if readyToEnter}<button class="retry" onclick={enterRig}>Open KimDog Controller</button>{/if}
      {/if}
    </div>
  </div>
{:else}
  {#if !appInfo?.safe_mode}<TelemetrySetupNotice onGames={() => navigate("games")} />{/if}
  <div class="shell" class:collapsed>
    <Sidebar
      items={navItems.filter((item) => (item.id !== "settings" || !customTitleBar) && (item.id !== "debug" || developerMode))}
      {currentPage}
      {collapsed}
      info={appInfo}
      onNavigate={navigate}
      onToggle={() => (collapsed = !collapsed)}
    />

    <main class="content">
      {#if appInfo?.safe_mode}
        <p class="safe-mode" role="status">Safe Mode · Hardware, input and telemetry are disabled. Relaunch without <code>--safe-mode</code> to use your rig.</p>
      {/if}
      {#if currentPage === "overview"}
        <OverviewPage onNavigate={navigate} />
      {:else if currentPage === "devices"}
        <DevicesPage safeMode={appInfo?.safe_mode ?? false} />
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
      {:else if currentPage === "stalks"}
        <StalksPage />
      {:else if currentPage === "profiles"}
        <ProfilesPage />
      {:else if currentPage === "led-studio"}
        <LedStudioPage />
      {:else if currentPage === "ambient"}
        <AmbientPage hardwareAvailable={appInfo?.platform === "Windows"} />
      {:else if currentPage === "games"}
        <GamesPage windows={appInfo?.platform === "Windows"} onTelemetry={() => navigate("game-telemetry")} />
      {:else if currentPage === "game-telemetry"}
        <GameTelemetryPage onGames={() => navigate("games")} />
      {:else if currentPage === "debug" && developerMode}
        <DebugPage />
      {:else if currentPage === "settings"}
        <SettingsPage onPreferences={(prefs) => { collapsed = prefs.compact_sidebar; developerMode = prefs.developer_mode; }} onRunSetup={reviewSetup} />
      {:else}
        <PlaceholderPage pageId={currentPage} />
      {/if}
    </main>
  </div>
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
  .app-body { flex: 1; min-height: 0; overflow: auto; }
  .boot {
    height: 100%;
    display: grid;
    place-items: center;
    background: var(--kmd-canvas);
  }
  .boot-card {
    text-align: center;
    padding: 48px 56px;
    background: var(--kmd-surface);
    border: 1px solid var(--kmd-stroke);
    border-radius: 16px;
  }
  .logo { width: 72px; height: 72px; object-fit: contain; }
  .subtitle {
    font-size: 13px;
    color: var(--kmd-muted);
    letter-spacing: 2px;
    text-transform: uppercase;
    margin-bottom: 28px;
  }
  .retry { margin-top:14px;border:1px solid var(--kmd-stroke);border-radius:8px;padding:8px 12px;background:var(--kmd-raised); }
  .boot-card h1 {font-size:22px;margin-bottom:14px;}
  .boot-checks {display:grid;gap:7px;width:min(460px,75vw);text-align:left;}
  .boot-row {display:flex;justify-content:space-between;align-items:center;gap:12px;padding:8px 10px;background:var(--kmd-navigation);border-radius:7px;}
  .boot-row span {font-size:11px;color:var(--kmd-muted);white-space:nowrap;}
  .boot-row.attention span {color:var(--kmd-warning);}
  .boot-card p { color: var(--kmd-muted); font-size: 13px; }
  .shell { display: flex; height: 100%; }
  .content { flex: 1; overflow: auto; background: var(--kmd-canvas); }
</style>
