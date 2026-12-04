<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  type NavItem = {
    id: string;
    label: string;
    icon: string;
    section?: string | null;
  };

  type AppInfo = {
    name: string;
    version: string;
    stage: string;
    platform: string;
  } | null;

  let {
    items = [],
    currentPage = "overview",
    collapsed = false,
    info = null,
    onNavigate,
    onToggle,
  }: {
    items: NavItem[];
    currentPage: string;
    collapsed: boolean;
    info: AppInfo;
    onNavigate: (id: string) => void;
    onToggle: () => void;
  } = $props();

  let lightsPaused = $state(false);
  let lightActionPending = $state(true);
  let lightError = $state("");

  onMount(() => {
    void invoke<boolean>("get_lights_paused").then((paused) => {
      lightsPaused = paused;
    }).catch((reason) => {
      lightError = String(reason);
    }).finally(() => {
      lightActionPending = false;
    });
  });

  async function toggleLights() {
    lightActionPending = true;
    lightError = "";
    try {
      lightsPaused = await invoke<boolean>("set_lights_paused", { paused: !lightsPaused });
    } catch (reason) {
      lightError = String(reason);
    } finally {
      lightActionPending = false;
    }
  }

  const sections = [
    { id: "hardware", label: "Hardware" },
    { id: "configuration", label: "Inputs & presets" },
    { id: "lighting", label: "Lighting" },
    { id: "integrations", label: "Games" },
  ];
  const topItems = $derived(items.filter((item) => !item.section));
  const groups = $derived(sections.map((section) => ({
    ...section,
    items: items.filter((item) => item.section === section.id && item.id !== "community"),
  })).filter((section) => section.items.length));
  const footerItems = $derived(items.filter((item) => item.section === "footer"));

  const icons: Record<string, string> = {
    collapse: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM9 4v16m7-11-3 3 3 3",
    expand: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM9 4v16m4-11 3 3-3 3",
    home: "m3 10 9-7 9 7v10H3z M9 20v-6h6v6",
    wheelbase: "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z M3 10l7 2m4 0 7-2m-9 4v8 M14 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0z",
    handbrake: "M3 19h18M6 16l10-9 3 3-8 8M5 7h4m-2-2v4",
    shifter: "M6 4v16m6-16v16m6-16v8H6",
    pedals: "M4 6h6v12H4z M14 4h6v14h-6z M6 9h2m-2 3h2m8-5h2m-2 3h2",
    stalks: "M3 12h18M7 8l-4 4 4 4m10-8 4 4-4 4",
    devices: "M8 3v5m8-5v5M6 8h12v3a6 6 0 0 1-12 0z M12 17v4",
    edit: "m4 15 11-11 5 5L9 20H4z M13 6l5 5",
    library: "M4 5h5v15H4z M9 5h5v15H9z M15 6l4-1 3 14-4 1z",
    power: "M12 3v9m4.5-6.5a8 8 0 1 1-9 0",
    light: "M9 18h6m-5 3h4M8 14a6 6 0 1 1 8 0l-1 2H9z",
    ambient: "M12 3v2m0 14v2M3 12h2m14 0h2M6 6l1 1m10 10 1 1m0-12-1 1M7 17l-1 1 M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0z",
    games: "M7 8h10a4 4 0 0 1 4 3l1 5c0 2-2 3-4 1l-2-2H8l-2 2c-2 2-4 1-4-1l1-5a4 4 0 0 1 4-3z M6 11v4m-2-2h4m8-1h.01m3 2h.01",
    debug: "M3 5h18v14H3z M7 9l3 3-3 3m6 0h4",
    settings: "M4 7h16M4 12h16M4 17h16M8 5v4m8 1v4m-6 1v4",
  };

</script>

{#snippet navIcon(name: string)}
  <svg class="icon" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <path d={icons[name] ?? "M10 12h4"} />
  </svg>
{/snippet}

{#snippet navButton(item: NavItem)}
  <button
    class="nav-item"
    class:active={currentPage === item.id}
    onclick={() => onNavigate(item.id)}
    title={item.label}
    aria-label={item.label}
    aria-current={currentPage === item.id ? "page" : undefined}
  >
    <span class="icon-tile">{@render navIcon(item.icon)}</span>
    {#if !collapsed}<span class="label">{item.label}</span>{/if}
  </button>
{/snippet}

<aside class="sidebar" class:collapsed>
  <div class="header">
    <div class="brand">
      <img src="/kimdog.png" alt="" width="32" height="32" />
      {#if !collapsed}<span>{info?.name ?? "KimDog Controller"}</span>{/if}
    </div>
    <button
      class="toggle"
      onclick={onToggle}
      aria-label={collapsed ? "Expand navigation" : "Collapse navigation"}
      title={collapsed ? "Expand navigation" : "Collapse navigation"}
      aria-expanded={!collapsed}
      aria-controls="sidebar-navigation"
    >
      {@render navIcon(collapsed ? "expand" : "collapse")}
    </button>
  </div>

  <nav id="sidebar-navigation" class="navigation" aria-label="Main navigation">
    <div class="overview">
      {#each topItems as item (item.id)}{@render navButton(item)}{/each}
    </div>
    {#each groups as section (section.id)}
      <div class="group" role="group" aria-label={section.label}>
        {#if !collapsed}<h2>{section.label}</h2>{/if}
        {#each section.items as item (item.id)}{@render navButton(item)}{/each}
      </div>
    {/each}
  </nav>

  <nav class="footer" aria-label="Quick controls and settings">
    <button class="nav-item light-action" class:paused={lightsPaused} onclick={toggleLights}
      disabled={lightActionPending} title={lightsPaused ? "Resume lights" : "Stop all lights"}
      aria-label={lightsPaused ? "Resume lights" : "Stop all lights"}>
      <span class="icon-tile">{@render navIcon("power")}</span>
      {#if !collapsed}<span class="label">{lightsPaused ? "Resume lights" : "Stop all lights"}</span>{/if}
    </button>
    {#if lightError && !collapsed}<p class="light-error" role="alert">{lightError}</p>{/if}
    {#each footerItems as item (item.id)}{@render navButton(item)}{/each}
    {#if !collapsed && info}<p class="version">v{info.version} · {info.stage}</p>{/if}
  </nav>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-width);
    min-height: 0;
    flex: 0 0 auto;
    display: flex;
    flex-direction: column;
    background: var(--kmd-navigation);
    border-inline-end: 1px solid var(--kmd-stroke);
  }

  .sidebar.collapsed { width: var(--sidebar-collapsed); }
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    min-height: 60px;
    padding: 8px 10px 8px 14px;
    border-bottom: 1px solid var(--kmd-stroke);
  }
  .brand { display: flex; align-items: center; min-width: 0; gap: 8px; }
  .brand img { object-fit: contain; }
  .brand span { color: var(--kmd-text); font-size: 14px; font-weight: 650; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .toggle {
    flex: 0 0 32px;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 7px;
    color: var(--kmd-muted);
  }
  .toggle:hover { background: var(--kmd-raised); color: var(--kmd-text); }

  .navigation { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding: 8px 8px 12px; scrollbar-width: thin; }
  .overview { margin-bottom: 6px; }
  .group { padding-block: 5px; }
  .group + .group { border-block-start: 1px solid var(--kmd-stroke); }
  h2 { color: var(--kmd-muted); font-size: 11px; font-weight: 650; padding: 5px 10px 4px; }

  .nav-item {
    position: relative;
    width: 100%;
    min-height: 35px;
    padding: 3px 8px;
    display: flex;
    align-items: center;
    gap: 7px;
    text-align: start;
    border-radius: 7px;
    color: var(--kmd-muted);
  }
  .nav-item:hover { background: var(--kmd-raised); color: var(--kmd-text); }
  .nav-item.active { background: var(--kmd-selection); color: var(--kmd-text); }
  .nav-item.active::before {
    content: "";
    position: absolute;
    inset: 8px auto 8px 0;
    width: 2px;
    border-radius: 3px;
    background: var(--kmd-accent);
  }
  .nav-item:focus-visible, .toggle:focus-visible { outline: 2px solid var(--kmd-accent); outline-offset: -2px; }
  .icon-tile { flex: 0 0 25px; width: 25px; height: 25px; display: grid; place-items: center; border-radius: 6px; }
  .active .icon-tile { color: var(--kmd-accent-hover); background: var(--kmd-selection); }
  .icon { width: 17px; height: 17px; }
  .label { font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  .footer { flex: 0 0 auto; border-top: 1px solid var(--kmd-stroke); padding: 6px 8px 9px; }
  .light-action.paused { color: var(--kmd-accent-hover); }
  .light-action:disabled { opacity: .65; }
  .light-error { color: var(--kmd-warning); font-size: 11px; padding-inline: 8px; overflow-wrap: anywhere; }
  .version { color: var(--kmd-muted); padding: 6px 10px 0; font-size: 11px; }

  .collapsed .header { flex-direction: column; min-height: 0; padding: 8px 4px; gap: 4px; }
  .collapsed .header img { width: 25px; height: 25px; }
  .collapsed .navigation, .collapsed .footer { padding-inline: 4px; }
  .collapsed .overview { margin-bottom: 0; }
  .collapsed .group { border-block-start: 1px solid var(--kmd-stroke); }
  .collapsed .nav-item { justify-content: center; padding-inline: 0; }
</style>
