<script lang="ts">
  import Icon from "./Icon.svelte";
  import { SECTIONS, sectionOf, type Section } from "../sections";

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

  const available = $derived(SECTIONS.filter((section) => section.pages.some((page) => items.some((item) => item.id === page))));
  const footerIds = ["debug", "settings"];
  const active = $derived(sectionOf(currentPage)?.id);
  // Going back to a section returns to the page last used there.
  const last: Record<string, string> = {};
  $effect(() => { if (active) last[active] = currentPage; });
</script>

{#snippet entry(section: Section)}
  <button class="item" class:active={active === section.id} aria-current={active === section.id ? "page" : undefined}
    title={section.label} aria-label={section.label} onclick={() => onNavigate(last[section.id] ?? section.pages[0])}>
    <Icon name={section.id} size={22} />
    {#if !collapsed}<span>{section.label}</span>{/if}
  </button>
{/snippet}

<aside aria-label="Navigation">
  <img src="/kimdog.png" alt="KimDog Controller" />
  <nav>
    {#each available.filter((section) => !footerIds.includes(section.id)) as section (section.id)}{@render entry(section)}{/each}
  </nav>
  <div class="footer">
    {#each available.filter((section) => footerIds.includes(section.id)) as section (section.id)}{@render entry(section)}{/each}
    <button class="item" onclick={onToggle} aria-expanded={!collapsed}
      aria-label={collapsed ? "Show labels" : "Hide labels"} title={collapsed ? "Show labels" : "Hide labels"}>
      <Icon name={collapsed ? "expand" : "collapse"} />
    </button>
  </div>
</aside>

<style>
  aside { width: 80px; flex: 0 0 80px; display: flex; flex-direction: column; align-items: center; min-height: 0; background: #0b0c11; border-right: 1px solid var(--kmd-stroke); user-select: none; }
  img { width: 40px; height: 40px; object-fit: contain; margin: 14px 0 12px; filter: drop-shadow(0 0 12px rgba(139, 92, 246, 0.55)); }
  nav, .footer { display: flex; flex-direction: column; gap: 8px; width: 100%; padding: 6px 10px; }
  nav { flex: 1; min-height: 0; overflow-y: auto; scrollbar-width: none; }
  .footer { padding-bottom: 12px; }
  .item { display: grid; justify-items: center; align-content: center; gap: 4px; width: 100%; min-height: 50px; padding: 6px 0; flex-shrink: 0; background: transparent; border: 1px solid transparent; box-shadow: none; color: var(--kmd-muted); border-radius: 12px; }
  .item span { font-size: 10.5px; font-weight: 600; }
  .item:hover:not(:disabled) { background: rgba(255, 255, 255, 0.05); border-color: transparent; color: var(--kmd-text); }
  .item.active { background: rgba(139, 92, 246, 0.18); color: var(--kmd-text); }
  .item.active :global(svg) { color: var(--kmd-accent); }
</style>
