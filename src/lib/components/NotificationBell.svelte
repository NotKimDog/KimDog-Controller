<script lang="ts">
  import Icon from "./Icon.svelte";
  import { clearNotices, markAllRead, notices } from "../notifications.svelte";

  let { onNavigate }: { onNavigate?: (page: string) => void } = $props();

  let expanded = $state(false);
  let root: HTMLDivElement;
  const unread = $derived(notices.list.filter((notice) => !notice.read).length);

  // Anything listed while the panel is open has been seen.
  function close() {
    if (!expanded) return;
    expanded = false;
    markAllRead();
  }

  function ago(at: number) {
    const minutes = Math.floor((Date.now() - at) / 60000);
    if (minutes < 1) return "Just now";
    if (minutes < 60) return `${minutes} min ago`;
    if (minutes < 24 * 60) return `${Math.floor(minutes / 60)} h ago`;
    return new Date(at).toLocaleDateString("en-GB", { day: "numeric", month: "short" });
  }
</script>

<svelte:window
  onpointerdown={(event) => { if (event.target instanceof Node && !root.contains(event.target)) close(); }}
  onkeydown={(event) => { if (event.key === "Escape") close(); }} />

<div class="bell" bind:this={root}>
  <button class="trigger" class:open={expanded} title="Notifications" aria-expanded={expanded}
    aria-label={unread ? `Notifications, ${unread} new` : "Notifications"}
    onclick={() => (expanded ? close() : (expanded = true))}>
    <Icon name="bell" />
    {#if unread}<b>{unread > 9 ? "9+" : unread}</b>{/if}
  </button>
  {#if expanded}
    <section aria-label="Notifications">
      <header>
        <strong>Notifications</strong>
        {#if notices.list.length}<button onclick={clearNotices}>Clear all</button>{/if}
      </header>
      <ul>
        {#each notices.list as notice (notice.id)}
          <li class:unread={!notice.read}>
            <button disabled={!notice.page || !onNavigate}
              onclick={() => { const page = notice.page; close(); if (page) onNavigate?.(page); }}>
              <span class="mark"><Icon name={notice.icon} size={17} /></span>
              <span><strong>{notice.title}</strong><small>{notice.text}</small></span>
              <time>{ago(notice.at)}</time>
            </button>
          </li>
        {:else}
          <li class="empty"><Icon name="bell" size={26} /><p>Nothing new.</p></li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .bell { position: relative; display: flex; }
  .trigger { position: relative; display: grid; place-items: center; width: 36px; height: 36px; padding: 0; border: 1px solid transparent; border-radius: 10px; background: transparent; box-shadow: none; color: var(--kmd-muted); }
  .trigger:hover:not(:disabled), .trigger.open { background: color-mix(in srgb, var(--kmd-glow) 16%, transparent); border-color: transparent; color: var(--kmd-text); }
  .trigger b { position: absolute; top: 2px; right: 1px; min-width: 16px; padding: 0 4px; border-radius: 9px; background: var(--kmd-accent-1); color: #fff; font-size: 10px; line-height: 16px; }
  section { position: absolute; z-index: 60; top: calc(100% + 10px); right: 0; width: 340px; overflow: hidden; border: 1px solid var(--kmd-stroke-hover); border-radius: 14px; background: var(--kmd-surface); box-shadow: 0 18px 48px rgba(0, 0, 0, 0.6); animation: drop 0.18s ease-out; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 12px 14px; border-bottom: 1px solid var(--kmd-stroke); }
  header button { padding: 0; border: 0; background: none; box-shadow: none; color: var(--kmd-accent); font-size: 12px; }
  ul { max-height: min(420px, 65vh); margin: 0; padding: 6px; overflow-y: auto; list-style: none; }
  li button { display: flex; align-items: flex-start; gap: 10px; width: 100%; padding: 9px 8px; border: 0; border-radius: 10px; background: transparent; box-shadow: none; color: inherit; text-align: start; font-weight: 400; }
  li button:disabled { opacity: 1; cursor: default; }
  li button:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); }
  li.unread button { background: color-mix(in srgb, var(--kmd-glow) 10%, transparent); }
  li button > span:nth-child(2) { flex: 1; min-width: 0; display: grid; gap: 2px; font-size: 13px; }
  .mark { display: grid; place-items: center; flex: none; width: 32px; height: 32px; border-radius: 10px; background: color-mix(in srgb, var(--kmd-glow) 16%, transparent); color: var(--kmd-accent); }
  small, time { color: var(--kmd-muted); font-size: 11.5px; }
  time { flex: none; }
  .empty { display: grid; justify-items: center; gap: 6px; padding: 26px; color: var(--kmd-muted); font-size: 13px; }
  .empty p { margin: 0; }
  @keyframes drop { from { opacity: 0; transform: translateY(-6px); } }
  @media (prefers-reduced-motion: reduce) { section { animation: none; } }
</style>
