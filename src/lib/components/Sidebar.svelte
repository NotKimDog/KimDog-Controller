<script lang="ts">
  import NavIcon from "./NavIcon.svelte";
  import AccountMenu from "./AccountMenu.svelte";
  import { SECTIONS, sectionOf, type Section } from "../sections";
  import { ui } from "../ui.svelte";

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
</script>

{#snippet entry(section: Section)}
  {@const playing = section.id === "games" && ui.gaming}
  <button class="item" class:active={active === section.id} aria-current={active === section.id ? "page" : undefined}
    title={playing ? `${section.label}, a game is running` : section.label} aria-label={section.label}
    onclick={() => onNavigate(section.id === "devices" ? "wheelbase" : last[section.id] ?? section.pages[0])}>
    <span class="tile"><NavIcon name={section.id} size={24} />{#if playing}<i></i>{/if}</span>
    <span class="label">{section.label}</span>
  </button>
{/snippet}

<aside aria-label="Navigation">
  <div class="account-slot">
    <AccountMenu onSettings={() => onNavigate("settings")} />
  </div>
  <nav>
    {#each main as section (section.id)}{@render entry(section)}{/each}
  </nav>
  <div class="footer">
    {#each footer as section (section.id)}{@render entry(section)}{/each}
  </div>
</aside>

<style>
  aside { position: relative; z-index: 25; width: 86px; flex: 0 0 86px; display: flex; flex-direction: column; min-height: 0; background: var(--kmd-navigation); border-right: 1px solid var(--kmd-stroke); user-select: none; }
  .account-slot { padding: 12px 8px; border-bottom: 1px solid var(--kmd-stroke); }
  nav { flex: 1; min-height: 0; overflow-y: auto; scrollbar-width: none; padding: 8px 6px; }
  .footer { padding: 8px 6px; border-top: 1px solid var(--kmd-stroke); }
  .item { position: relative; display: flex; flex-direction: column; align-items: center; gap: 4px; width: 100%; margin-bottom: 6px; padding: 9px 2px 7px; border: 1px solid transparent; border-radius: 10px; background: transparent; box-shadow: none; color: var(--kmd-muted); }
  .item:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-glow) 12%, transparent); border-color: transparent; color: var(--kmd-text); }
  .item.active { background: color-mix(in srgb, var(--kmd-glow) 16%, transparent); border-color: color-mix(in srgb, var(--kmd-glow) 45%, transparent); color: var(--kmd-accent); }
  /* The marker on the rail's edge. */
  .item.active::before { content: ""; position: absolute; inset-inline-start: -7px; top: 10px; bottom: 10px; width: 3px; border-radius: 0 3px 3px 0; background: var(--kmd-accent-1); box-shadow: 0 0 12px 2px color-mix(in srgb, var(--kmd-glow) 80%, transparent); }
  .tile { position: relative; display: grid; place-items: center; }
  .label { max-width: 100%; font-size: 11px; font-weight: 700; line-height: 1.2; text-align: center; }
  i { position: absolute; top: -2px; right: -6px; width: 9px; height: 9px; border-radius: 50%; border: 2px solid var(--kmd-navigation); background: var(--kmd-live); box-shadow: 0 0 8px var(--kmd-live); }
  i::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; background: var(--kmd-live); opacity: 0; animation: state-pulse 1.8s ease-out infinite; }
  @media (prefers-reduced-motion: reduce) { i::after { animation: none; } }
</style>
