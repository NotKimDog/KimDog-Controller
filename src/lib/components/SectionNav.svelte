<script lang="ts">
  // The pages of one section, as slanted tabs.
  import type { Section } from "../sections";

  type NavItem = { id: string; label: string };

  let { section, items, currentPage, onNavigate }: {
    section: Section; items: NavItem[]; currentPage: string; onNavigate: (id: string) => void;
  } = $props();

  const pages = $derived(section.pages.flatMap((page) => items.filter((item) => item.id === page)));
</script>

<nav class="tabs" aria-label={`${section.label} pages`}>
  {#each pages as item (item.id)}
    <button class:active={currentPage === item.id} aria-current={currentPage === item.id ? "page" : undefined}
      title={item.label} aria-label={item.label} onclick={() => onNavigate(item.id)}>
      <span>{item.label}</span>
    </button>
  {/each}
</nav>

<style>
  .tabs { display: flex; gap: 4px; padding: 14px clamp(18px, 3vw, 36px) 0; }
  .tabs button { min-width: 190px; padding: 10px 28px; border: 0; border-radius: 0; box-shadow: none; background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); color: var(--kmd-muted); clip-path: polygon(14px 0, 100% 0, calc(100% - 14px) 100%, 0 100%); }
  .tabs button.active { background: var(--ember); color: var(--kmd-accent-ink); font-weight: 700; }
  .tabs button:focus-visible { outline-offset: -4px; }
</style>
