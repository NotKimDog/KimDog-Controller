<script lang="ts">
  import NavIcon from "./NavIcon.svelte";
  import AccountMenu from "./AccountMenu.svelte";
  import { SECTIONS, sectionOf, type Section } from "../sections";
  import { ui } from "../ui.svelte";

  type NavItem = { id: string; label: string; section?: string | null };

  let {
    items = [],
    currentPage,
    collapsed = false,
    onNavigate,
    onToggle,
  }: {
    items: NavItem[];
    currentPage: string;
    collapsed?: boolean;
    onNavigate: (id: string) => void;
    onToggle: () => void;
  } = $props();

  // The rail's headings. A section left out of the app drops out of its group.
  const GROUPS = [
    { label: "Drive", sections: ["overview", "devices", "ambient"] },
    { label: "Play", sections: ["games"] },
    { label: "Setup", sections: ["profiles"] },
  ];

  const available = $derived(SECTIONS.filter((section) => section.pages.some((page) => items.some((item) => item.id === page))));
  const groups = $derived(
    GROUPS.map((group) => ({ ...group, entries: group.sections.flatMap((id) => available.filter((section) => section.id === id)) }))
      .filter((group) => group.entries.length),
  );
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
    onclick={() => onNavigate(last[section.id] ?? section.pages[0])}>
    <span class="tile"><NavIcon name={section.id} />{#if playing}<i></i>{/if}</span>
    <span class="label">{section.label}</span>
  </button>
{/snippet}

<aside class:collapsed aria-label="Navigation">
  <div class="account-slot">
    <AccountMenu wide={!collapsed} onSettings={() => onNavigate("settings")} />
  </div>
  <nav>
    {#each groups as group (group.label)}
      <h2>{group.label}</h2>
      {#each group.entries as section (section.id)}{@render entry(section)}{/each}
    {/each}
  </nav>
  <div class="footer">
    {#each footer as section (section.id)}{@render entry(section)}{/each}
    <button class="item toggle" onclick={onToggle} aria-expanded={!collapsed}
      aria-label={collapsed ? "Show labels" : "Hide labels"} title={collapsed ? "Show labels" : "Hide labels"}>
      <span class="tile"><NavIcon name={collapsed ? "expand" : "collapse"} size={18} /></span>
      <span class="label">Collapse</span>
    </button>
  </div>
</aside>

<style>
  aside { position: relative; z-index: 25; width: 204px; flex: 0 0 204px; display: flex; flex-direction: column; min-height: 0; background: linear-gradient(180deg, color-mix(in srgb, var(--kmd-glow) 16%, transparent), transparent 30%), linear-gradient(0deg, color-mix(in srgb, var(--kmd-glow) 8%, transparent), transparent 24%), var(--kmd-navigation); border-right: 1px solid var(--kmd-stroke); user-select: none; transition: width 0.2s ease, flex-basis 0.2s ease; }
  aside.collapsed { width: 78px; flex-basis: 78px; }
  .account-slot { padding: 14px 12px; border-bottom: 1px solid var(--kmd-stroke); }
  nav { flex: 1; min-height: 0; overflow-y: auto; scrollbar-width: none; padding: 4px 12px 8px; }
  h2 { margin: 16px 0 6px; padding-inline-start: 8px; font-size: 10px; font-weight: 800; letter-spacing: 0.24em; text-transform: uppercase; color: var(--kmd-muted); opacity: 0.65; }
  .footer { padding: 10px 12px 12px; border-top: 1px solid var(--kmd-stroke); }
  .item { position: relative; display: flex; align-items: center; gap: 12px; width: 100%; margin-bottom: 4px; padding: 5px 8px; border: 1px solid transparent; border-radius: 14px; background: transparent; box-shadow: none; color: var(--kmd-muted); text-align: start; }
  .item:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-glow) 10%, transparent); border-color: transparent; color: var(--kmd-text); }
  .item.active { background: linear-gradient(90deg, color-mix(in srgb, var(--kmd-glow) 30%, transparent), color-mix(in srgb, var(--kmd-glow) 6%, transparent)); border-color: color-mix(in srgb, var(--kmd-glow) 35%, transparent); color: var(--kmd-text); }
  /* The glowing marker on the rail's edge. */
  .item.active::before { content: ""; position: absolute; inset-inline-start: -13px; top: 9px; bottom: 9px; width: 4px; border-radius: 0 4px 4px 0; background: var(--kmd-accent-1); box-shadow: 0 0 14px 2px color-mix(in srgb, var(--kmd-glow) 80%, transparent); }
  .tile { position: relative; display: grid; place-items: center; flex: none; width: 36px; height: 36px; border-radius: 11px; background: color-mix(in srgb, var(--kmd-ink) 4.5%, transparent); transition: background 0.15s ease, box-shadow 0.15s ease; }
  .item:hover .tile { background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); }
  .item.active .tile { background: linear-gradient(135deg, var(--kmd-accent-1), var(--kmd-accent-3)); box-shadow: 0 6px 18px color-mix(in srgb, var(--kmd-glow) 50%, transparent); color: #fff; }
  .label { font-size: 13px; font-weight: 700; white-space: nowrap; overflow: hidden; }
  i { position: absolute; top: -2px; right: -2px; width: 9px; height: 9px; border-radius: 50%; border: 2px solid var(--kmd-navigation); background: var(--kmd-live); box-shadow: 0 0 8px var(--kmd-live); }
  i::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; background: var(--kmd-live); opacity: 0; animation: state-pulse 1.8s ease-out infinite; }
  @media (prefers-reduced-motion: reduce) { i::after { animation: none; } }
  .toggle { margin-bottom: 0; }
  .toggle .tile { background: transparent; }
  .collapsed .item { justify-content: center; padding-inline: 0; }
  .collapsed .label { display: none; }
  /* Headings become dividers when there is no room for words. */
  .collapsed h2 { height: 1px; margin: 10px 8px; padding: 0; overflow: hidden; font-size: 0; background: var(--kmd-stroke-hover); }
  @media (prefers-reduced-motion: reduce) { aside { transition: none; } }
</style>
