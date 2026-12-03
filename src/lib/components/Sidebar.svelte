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

  const icons: Record<string, string> = {
    home: "\uE80F",
    wheelbase: "\uE7FC",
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
</script>

<aside class="sidebar" class:collapsed>
  <div class="header">
    <button class="toggle" onclick={onToggle} aria-label={collapsed ? "Expand navigation" : "Collapse navigation"} aria-expanded={!collapsed}>
      <span class="icon" aria-hidden="true">&#xE700;</span>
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
        <span class="icon" aria-hidden="true">{icons[item.icon] ?? "•"}</span>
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
        <span class="icon" aria-hidden="true">{icons[item.icon] ?? "•"}</span>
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
    text-align: center;
    font: 16px "Segoe Fluent Icons", "Segoe MDL2 Assets";
    flex-shrink: 0;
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
