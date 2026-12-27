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
  .tabs { display: flex; gap: 26px; padding: 10px 24px 0; border-bottom: 1px solid var(--kmd-stroke); }
  .tabs button { padding: 8px 0 10px; border: 0; border-bottom: 3px solid transparent; border-radius: 0; background: none; box-shadow: none; color: var(--kmd-muted); font-weight: 700; }
  .tabs button:hover:not(:disabled) { background: none; color: var(--kmd-text); }
  .tabs button.active { border-bottom-color: var(--kmd-accent-1); color: var(--kmd-text); }
</style>
