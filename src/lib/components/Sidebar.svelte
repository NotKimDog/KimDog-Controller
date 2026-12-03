<script lang="ts">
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

  const mainItems = $derived(items.filter((i) => !i.section || i.section === "lighting" || i.section === "integrations"));
  const footerItems = $derived(items.filter((i) => i.section === "footer"));

  const windowsIcons: Record<string, string> = {
    menu: "\uE700",
    home: "\uE80F",
    wheelbase: "\uE7FC",
    handbrake: "\uE8AB",
    shifter: "\uE8FD",
    pedals: "\uE9D9",
    stalks: "\uE8AB",
    devices: "\uE71D",
    edit: "\uE70F",
    library: "\uE8F1",
    light: "\uE7E6",
    ambient: "\uE7E6",
    games: "\uE774",
    people: "\uE716",
    debug: "\uE756",
    settings: "\uE713",
  };

  const icons: Record<string, string> = {
    menu: "M4 6h16M4 12h16M4 18h16",
    home: "m3 10 9-7 9 7v10H3z M9 20v-6h6v6",
    wheelbase: "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z M3 10l7 2m4 0 7-2m-9 4v8 M14 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0z",
    handbrake: "M3 19h18M6 16l10-9 3 3-8 8M5 7h4m-2-2v4",
    shifter: "M6 4v16m6-16v16m6-16v8H6",
    pedals: "M4 6h6v12H4z M14 4h6v14h-6z M6 9h2m-2 3h2m8-5h2m-2 3h2",
    stalks: "M3 12h18M7 8l-4 4 4 4m10-8 4 4-4 4",
    devices: "M8 3v5m8-5v5M6 8h12v3a6 6 0 0 1-12 0z M12 17v4",
    edit: "m4 15 11-11 5 5L9 20H4z M13 6l5 5",
    library: "M4 5h5v15H4z M9 5h5v15H9z M15 6l4-1 3 14-4 1z",
    light: "M9 18h6m-5 3h4M8 14a6 6 0 1 1 8 0l-1 2H9z",
    ambient: "M12 3v2m0 14v2M3 12h2m14 0h2M6 6l1 1m10 10 1 1m0-12-1 1M7 17l-1 1 M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0z",
    games: "M7 8h10a4 4 0 0 1 4 3l1 5c0 2-2 3-4 1l-2-2H8l-2 2c-2 2-4 1-4-1l1-5a4 4 0 0 1 4-3z M6 11v4m-2-2h4m8-1h.01m3 2h.01",
    people: "M15 8a3 3 0 1 1-6 0 3 3 0 0 1 6 0z M5 20v-2a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v2",
    debug: "M3 5h18v14H3z M7 9l3 3-3 3m6 0h4",
    settings: "M4 7h16M4 12h16M4 17h16M8 5v4m8 1v4m-6 1v4",
  };

</script>

{#snippet navIcon(name: string)}
  {#if info?.platform === "Windows"}
    <span class="icon windows-icon" aria-hidden="true">{windowsIcons[name] ?? "•"}</span>
  {:else}
    <svg class="icon" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d={icons[name] ?? "M10 12h4"} />
    </svg>
  {/if}
{/snippet}

<aside class="sidebar" class:collapsed>
  <div class="header">
    <button class="toggle" onclick={onToggle} aria-label={collapsed ? "Expand navigation" : "Collapse navigation"} aria-expanded={!collapsed}>
      {@render navIcon("menu")}
    </button>
  </div>
  {#if !collapsed}
    <div class="brand">
      <img src="/kimdog.png" alt="" width="40" height="40" />
      <div>
        <div class="brand-name">{info?.name ?? "KimDog Controller"}</div>
        <div class="brand-sub">SIM HARDWARE CONTROL</div>
      </div>
    </div>
  {/if}

  <nav class="nav" aria-label="Main navigation">
    {#each mainItems as item (item.id)}
      {#if item.id === "led-studio"}<hr />{/if}
      <button
        class="nav-item"
        class:active={currentPage === item.id}
        onclick={() => onNavigate(item.id)}
        disabled={item.id === "community"}
        title={item.id === "community" ? "Community is unavailable in this build" : item.label}
        aria-label={item.label}
        aria-current={currentPage === item.id ? "page" : undefined}
      >
        {@render navIcon(item.icon)}
        {#if !collapsed}
          <span class="label">{item.label}{item.id === "community" ? " · Unavailable" : ""}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="footer">
    {#each footerItems as item}
      <button
        class="nav-item"
        class:active={currentPage === item.id}
        onclick={() => onNavigate(item.id)}
        title={item.label}
        aria-label={item.label}
        aria-current={currentPage === item.id ? "page" : undefined}
      >
        {@render navIcon(item.icon)}
        {#if !collapsed}
          <span class="label">{item.label}</span>
        {/if}
      </button>
    {/each}

    {#if !collapsed && info}
      <div class="version">
        v{info.version} · {info.stage}
      </div>
    {/if}
  </div>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-width);
    background: var(--kmd-navigation);
    border-right: 1px solid var(--kmd-stroke);
    display: flex;
    flex-direction: column;
    transition: width 0.2s ease;
    flex-shrink: 0;
  }
  .sidebar.collapsed {
    width: var(--sidebar-collapsed);
  }

  .header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px;
  }
  .toggle {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    color: var(--kmd-muted);
    flex-shrink: 0;
  }
  .toggle:hover {
    background: var(--kmd-raised);
    color: var(--kmd-text);
  }
  .brand { display: flex; align-items: center; gap: 10px; padding: 12px 12px 16px; }
  .brand img { flex-shrink: 0; object-fit: contain; }
  hr { margin: 6px 8px; border: 0; border-top: 1px solid var(--kmd-stroke); }
  .brand-name {
    font-weight: 600;
    font-size: 15px;
  }
  .brand-sub {
    font-size: 10px;
    color: var(--kmd-muted);
    letter-spacing: 0.8px;
    margin-top: 2px;
  }

  .nav {
    flex: 1;
    padding: 0 4px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 8px;
    color: var(--kmd-muted);
    text-align: left;
    width: 100%;
    transition: background 0.15s, color 0.15s;
  }
  .nav-item:hover {
    background: var(--kmd-raised);
    color: var(--kmd-text);
  }
  .collapsed .nav-item { padding-inline: 0; justify-content: center; }
  .nav-item.active {
    position: relative;
    background: var(--kmd-selection);
    color: var(--kmd-accent);
  }
  .nav-item.active::before { content: ""; position: absolute; left: 0; height: 16px; width: 3px; border-radius: 3px; background: var(--kmd-accent); }
  .icon {
    width: 20px;
    height: 18px;
    flex-shrink: 0;
  }
  .windows-icon {
    height: auto;
    text-align: center;
    font: 16px "Segoe Fluent Icons", "Segoe MDL2 Assets";
  }
  .label {
    font-size: 13.5px;
    white-space: nowrap;
    overflow: hidden;
  }

  .footer {
    padding: 8px 4px;
    border-top: 1px solid var(--kmd-stroke);
  }
  .version {
    font-size: 11px;
    color: var(--kmd-muted);
    padding: 10px 12px 4px;
  }
</style>
