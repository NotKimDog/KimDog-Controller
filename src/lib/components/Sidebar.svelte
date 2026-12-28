<script lang="ts">
  import { onMount } from "svelte";
  import { health, watchServices } from "../services.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { emit } from "@tauri-apps/api/event";
  import NavIcon from "./NavIcon.svelte";
  import AccountMenu from "./AccountMenu.svelte";
  import { SECTIONS, sectionOf, type Section } from "../sections";
  import { ui } from "../ui.svelte";
  import { selected } from "../selected-device.svelte";

  type NavItem = { id: string; label: string; section?: string | null };

  let {
    items = [],
    currentPage,
    onNavigate,
  }: {
    items: NavItem[];
    currentPage: string;
    onNavigate: (id: string) => void;
  } = $props();

  // Each group's heading and what is under it. "manager" is the device manager, which shares a section.
  const GROUPS: [string, string[]][] = [
    ["", ["overview"]],
    ["Your Rig", ["devices", "manager", "ambient"]],
    ["Driving", ["games", "profiles"]],
  ];

  const available = $derived(SECTIONS.filter((section) => section.pages.some((page) => items.some((item) => item.id === page))));
  const groups = $derived(GROUPS.map(([heading, ids]) => ({
    heading,
    entries: ids.flatMap((id) => id === "manager"
      ? (items.some((item) => item.id === "devices") ? [null] : [])
      : available.filter((section) => section.id === id)),
  })).filter((group) => group.entries.length));
  const footer = $derived(available.filter((section) => ["debug", "settings"].includes(section.id)));
  const active = $derived(sectionOf(currentPage)?.id);
  // Going back to a section returns to the page last used there.
  const last: Record<string, string> = {};
  $effect(() => { if (active) last[active] = currentPage; });
  // Device manager has its own entry under Devices, which opens the wheel base.
  const managing = $derived(currentPage === "devices");

  function openManager() {
    selected.id = null;
    onNavigate("devices");
  }

  const narrow = $derived(ui.compactSidebar);

  // Remembered with the other settings, so it follows the account to another PC.
  async function toggle() {
    ui.compactSidebar = !ui.compactSidebar;
    try {
      const settings = await invoke<{ compact_sidebar: boolean }>("get_application_settings");
      settings.compact_sidebar = ui.compactSidebar;
      await invoke("save_application_settings", { settings });
      // The Settings page holds its own copy, which would otherwise put the old one back.
      await emit("settings-changed");
    } catch { /* It stays as chosen until KimDog Controller closes. */ }
  }
  onMount(watchServices);
</script>

{#snippet entry(section: Section)}
  {@const playing = section.id === "games" && ui.gaming}
  {@const troubled = section.id === "settings" && health.down > 0}
  {@const here = active === section.id && !(section.id === "devices" && managing)}
  <button class="item" class:active={here} aria-current={here ? "page" : undefined}
    title={playing ? `${section.label}, a game is running` : troubled ? "Something is down. See Settings, Status." : narrow ? section.label : undefined} aria-label={section.label}
    onclick={() => onNavigate(section.id === "devices" ? "wheelbase" : last[section.id] ?? section.pages[0])}>
    <span class="glyph"><NavIcon name={section.id} size={19} />{#if playing}<i></i>{:else if troubled}<i class="trouble"></i>{/if}</span>
    <span class="label">{section.label}</span>
    {#if playing}<span class="playing">Live</span>{/if}
  </button>
{/snippet}

<aside class:narrow aria-label="Navigation">
  <div class="account-slot">
    <AccountMenu wide={!narrow} onSettings={() => onNavigate("settings")} />
  </div>
  <nav>
    {#each groups as group (group.heading)}
      {#if group.heading}<h2>{group.heading}</h2>{/if}
      {#each group.entries as section (section?.id ?? "manager")}
        {#if section}
          {@render entry(section)}
        {:else}
          <button class="item" class:active={managing} aria-current={managing ? "page" : undefined}
            title={narrow ? "All Devices" : "Everything that is plugged in"} aria-label="All Devices" onclick={openManager}>
            <span class="glyph"><NavIcon name="manager" size={19} /></span>
            <span class="label">All Devices</span>
          </button>
        {/if}
      {/each}
    {/each}
  </nav>
  <div class="footer">
    {#each footer as section (section.id)}{@render entry(section)}{/each}
    <button class="item" title={narrow ? "Widen the Sidebar" : undefined} aria-label={narrow ? "Widen the Sidebar" : "Narrow the Sidebar"} onclick={() => void toggle()}>
      <span class="glyph"><NavIcon name={narrow ? "expand" : "collapse"} size={19} /></span>
      <span class="label">Collapse</span>
    </button>
  </div>
</aside>

<style>
  .glyph i.trouble { background: var(--kmd-warning); box-shadow: 0 0 6px var(--kmd-warning); }
  aside { position: relative; z-index: 25; width: 196px; flex: 0 0 196px; display: flex; flex-direction: column; gap: 10px; min-height: 0; padding: 10px; background: var(--kmd-navigation); border-right: 1px solid var(--kmd-stroke); user-select: none; transition: width 0.18s ease, flex-basis 0.18s ease; }
  aside.narrow { width: 64px; flex-basis: 64px; padding: 10px 8px; }
  .account-slot { display: grid; grid-template-columns: minmax(0, 1fr); padding-bottom: 8px; border-bottom: 1px solid var(--kmd-stroke); }
  nav { flex: 1; display: flex; flex-direction: column; gap: 2px; min-height: 0; overflow-y: auto; scrollbar-width: none; }
  h2 { margin: 14px 10px 4px; color: var(--kmd-muted); font-size: 10px; font-weight: 700; letter-spacing: 0.12em; text-transform: uppercase; white-space: nowrap; }
  .footer { display: flex; flex-direction: column; gap: 2px; padding-top: 8px; border-top: 1px solid var(--kmd-stroke); }
  .item { position: relative; display: flex; flex-shrink: 0; align-items: center; gap: 11px; width: 100%; height: 36px; padding: 0 10px; border: 0; border-radius: 8px; background: transparent; box-shadow: none; color: var(--kmd-muted); font-size: 13px; font-weight: 600; text-align: start; white-space: nowrap; }
  .item:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); color: var(--kmd-text); }
  .item.active, .item.active:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); color: var(--kmd-text); }
  .item.active::before { content: ""; position: absolute; inset-block: 9px; inset-inline-start: 0; width: 3px; border-radius: 3px; background: var(--kmd-accent-1); }
  .item:focus-visible { outline-offset: -2px; }
  .glyph { position: relative; display: grid; flex: none; place-items: center; width: 24px; }
  .item.active .glyph { color: var(--kmd-accent); }
  .item > .label { flex: 1; overflow: hidden; text-overflow: ellipsis; }
  .playing { color: var(--kmd-live); font-size: 10px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; }
  .narrow .label, .narrow .playing { display: none; }
  .narrow .item { justify-content: center; padding: 0; }
  /* A heading with no room for its words is a line between groups. */
  .narrow h2 { height: 1px; margin: 7px 6px; overflow: hidden; background: var(--kmd-stroke); color: transparent; }
  i { position: absolute; top: -2px; right: -1px; width: 8px; height: 8px; border-radius: 50%; border: 2px solid var(--kmd-navigation); background: var(--kmd-live); box-shadow: 0 0 8px var(--kmd-live); }
  @media (prefers-reduced-motion: reduce) { aside { transition: none; } }
</style>
