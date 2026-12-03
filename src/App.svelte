<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import OverviewPage from "./lib/pages/OverviewPage.svelte";
  import WheelbasePage from "./lib/pages/WheelbasePage.svelte";
  import DevicesPage from "./lib/pages/DevicesPage.svelte";
  import StalksPage from "./lib/pages/StalksPage.svelte";
  import MappingPage from "./lib/pages/MappingPage.svelte";
  import ProfilesPage from "./lib/pages/ProfilesPage.svelte";
  import LedStudioPage from "./lib/pages/LedStudioPage.svelte";
  import AmbientPage from "./lib/pages/AmbientPage.svelte";
  import GamesPage from "./lib/pages/GamesPage.svelte";
  import SettingsPage from "./lib/pages/SettingsPage.svelte";
  import PlaceholderPage from "./lib/pages/PlaceholderPage.svelte";

  type NavItem = { id: string; label: string; icon: string; section?: string | null };
  type AppInfo = { name: string; version: string; stage: string; platform: string };

  let currentPage = $state("overview");
  let navItems = $state<NavItem[]>([]);
  let appInfo = $state<AppInfo | null>(null);
  let collapsed = $state(false);
  let loading = $state(true);

  onMount(async () => {
    try {
      const [info, nav, prefs] = await Promise.all([
        invoke<AppInfo>("get_app_info"),
        invoke<NavItem[]>("get_navigation"),
        invoke<{compact_sidebar:boolean}>("get_application_settings"),
      ]);
      appInfo = info;
      navItems = nav;
      collapsed = prefs.compact_sidebar;
    } catch (e) {
      console.error(e);
      appInfo = {
        name: "KimDog Controller",
        version: "0.1.0",
        stage: "Early Access",
        platform: "Windows",
      };
      navItems = [
        { id: "overview", label: "Overview", icon: "home" },
        { id: "devices", label: "Device Manager", icon: "devices" },
        { id: "wheelbase", label: "Wheelbase", icon: "wheelbase" },
        { id: "mapping", label: "Button mapping", icon: "edit" },
        { id: "stalks", label: "Indicator Stalks", icon: "stalks" },
        { id: "profiles", label: "Profiles", icon: "library" },
        { id: "led-studio", label: "Lighting Studio", icon: "light", section: "lighting" },
        { id: "ambient", label: "Ambient RGB", icon: "ambient", section: "lighting" },
        { id: "games", label: "Game integrations", icon: "games", section: "integrations" },
        { id: "community", label: "Community", icon: "people", section: "integrations" },
        { id: "settings", label: "Settings", icon: "settings", section: "footer" },
      ];
    } finally {
      loading = false;
    }
  });

  function navigate(id: string) {
    currentPage = id;
  }
</script>

{#if loading}
  <div class="boot">
    <div class="boot-card">
      <img class="logo" src="/kimdog.png" alt="" />
      <div class="subtitle">KimDog Controller</div>
      <div class="spinner"></div>
      <p>Starting Early Access…</p>
    </div>
  </div>
{:else}
  <div class="shell" class:collapsed>
    <Sidebar
      items={navItems}
      {currentPage}
      {collapsed}
      info={appInfo}
      onNavigate={navigate}
      onToggle={() => (collapsed = !collapsed)}
    />

    <main class="content">
      {#if currentPage === "overview"}
        <OverviewPage onNavigate={navigate} />
      {:else if currentPage === "devices"}
        <DevicesPage />
      {:else if currentPage === "wheelbase"}
        <WheelbasePage />
      {:else if currentPage === "mapping"}
        <MappingPage />
      {:else if currentPage === "stalks"}
        <StalksPage />
      {:else if currentPage === "profiles"}
        <ProfilesPage />
      {:else if currentPage === "led-studio"}
        <LedStudioPage />
      {:else if currentPage === "ambient"}
        <AmbientPage />
      {:else if currentPage === "games"}
        <GamesPage />
      {:else if currentPage === "settings"}
        <SettingsPage onPreferences={(prefs) => collapsed = prefs.compact_sidebar} />
      {:else}
        <PlaceholderPage pageId={currentPage} />
      {/if}
    </main>
  </div>
{/if}

<style>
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
  .spinner {
    width: 36px;
    height: 36px;
    border: 3px solid var(--kmd-stroke);
    border-top-color: var(--kmd-accent);
    border-radius: 50%;
    margin: 0 auto 16px;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  .boot-card p { color: var(--kmd-muted); font-size: 13px; }
  .shell { display: flex; height: 100%; }
  .content { flex: 1; overflow: auto; background: var(--kmd-canvas); }
</style>
