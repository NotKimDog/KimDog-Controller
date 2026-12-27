<script lang="ts">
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

  const ORDER = ["overview", "devices", "games", "ambient", "profiles"];

  const available = $derived(SECTIONS.filter((section) => section.pages.some((page) => items.some((item) => item.id === page))));
  const main = $derived(ORDER.flatMap((id) => available.filter((section) => section.id === id)));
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
</script>

{#snippet entry(section: Section)}
  {@const playing = section.id === "games" && ui.gaming}
  {@const here = active === section.id && !(section.id === "devices" && managing)}
  <button class="item" class:active={here} aria-current={here ? "page" : undefined}
    title={playing ? `${section.label}, a game is running` : section.label} aria-label={section.label}
    onclick={() => onNavigate(section.id === "devices" ? "wheelbase" : last[section.id] ?? section.pages[0])}>
    <span class="tile"><NavIcon name={section.id} size={28} />{#if playing}<i></i>{/if}</span>
    <span class="label">{section.label}</span>
  </button>
{/snippet}

<aside aria-label="Navigation">
  <div class="account-slot">
    <AccountMenu onSettings={() => onNavigate("settings")} />
  </div>
  <nav>
    {#each main as section (section.id)}
      {@render entry(section)}
      {#if section.id === "devices" && items.some((item) => item.id === "devices")}
        <button class="item" class:active={managing} aria-current={managing ? "page" : undefined}
          title="Device manager: everything that is plugged in" onclick={openManager}>
          <span class="tile"><NavIcon name="manager" size={28} /></span>
          <span class="label">All devices</span>
        </button>
      {/if}
    {/each}
  </nav>
  <div class="footer">
    {#each footer as section (section.id)}{@render entry(section)}{/each}
  </div>
</aside>

<style>
  aside { position: relative; z-index: 25; width: 92px; flex: 0 0 92px; display: flex; flex-direction: column; min-height: 0; background: var(--kmd-navigation); border-right: 1px solid var(--kmd-stroke); user-select: none; }
  .account-slot { display: grid; justify-items: center; padding: 14px 8px; border-bottom: 1px solid var(--kmd-stroke); }
  nav { flex: 1; min-height: 0; overflow-y: auto; scrollbar-width: none; }
  .footer { border-top: 1px solid var(--kmd-stroke); }
  /* Each entry is the full width of the rail, lit from its edge when open. */
  .item { position: relative; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 7px; width: 100%; height: 82px; padding: 0 3px; border: 0; border-radius: 0; background: transparent; box-shadow: none; color: var(--kmd-muted); }
  .item:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); color: var(--kmd-text); }
  .item.active, .item.active:hover:not(:disabled) { background: linear-gradient(90deg, color-mix(in srgb, var(--kmd-glow) 38%, transparent), color-mix(in srgb, var(--kmd-glow) 6%, transparent)); color: var(--kmd-text); }
  .item.active::before { content: ""; position: absolute; inset-block: 0; inset-inline-start: 0; width: 4px; background: var(--kmd-accent-1); box-shadow: 0 0 14px 1px color-mix(in srgb, var(--kmd-glow) 80%, transparent); }
  .item:focus-visible { outline-offset: -4px; }
  .tile { position: relative; display: grid; place-items: center; transition: transform 0.15s ease; }
  .item:hover .tile { transform: translateY(-1px) scale(1.06); }
  .item.active .tile { color: var(--kmd-accent); filter: drop-shadow(0 0 7px color-mix(in srgb, var(--kmd-glow) 85%, transparent)); }
  .label { max-width: 100%; font-size: 11.5px; font-weight: 700; line-height: 1.15; text-align: center; }
  i { position: absolute; top: -2px; right: -6px; width: 9px; height: 9px; border-radius: 50%; border: 2px solid var(--kmd-navigation); background: var(--kmd-live); box-shadow: 0 0 8px var(--kmd-live); }
  i::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; background: var(--kmd-live); opacity: 0; animation: state-pulse 1.8s ease-out infinite; }
  @media (prefers-reduced-motion: reduce) { i::after { animation: none; } }
</style>
