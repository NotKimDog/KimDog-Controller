<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Guide = { game: string; steps: string[] };
  let { onGames }: { onGames: () => void } = $props();
  let guide = $state<Guide | null>(null);
  let dismissed = "";
  let pending = false;
  let mounted = true;

  async function refresh() {
    if (pending) return;
    pending = true;
    try {
      const status = await invoke<{ setup: Guide | null; active_game: string | null }>("get_telemetry_status");
      if (!mounted) return;
      if (status.active_game !== dismissed) dismissed = "";
      guide = status.setup?.game !== dismissed ? status.setup : null;
    } catch {
      if (mounted) guide = null;
    } finally {
      pending = false;
    }
  }

  function dismiss() {
    dismissed = guide?.game ?? "";
    guide = null;
  }

  onMount(() => {
    void refresh();
    const timer = window.setInterval(refresh, 1200);
    return () => { mounted = false; window.clearInterval(timer); };
  });
</script>

{#if guide}
  <aside class="notice" aria-labelledby="telemetry-setup-title" aria-live="polite">
    <h2 id="telemetry-setup-title">{guide.game} telemetry setup</h2>
    <ol>
      {#each guide.steps as step}<li>{step}</li>{/each}
    </ol>
    <div class="actions">
      <button onclick={() => { dismiss(); onGames(); }}>Open Games</button>
      <button onclick={dismiss}>Dismiss</button>
    </div>
  </aside>
{/if}

<style>
  .notice {
    position: fixed; z-index: 30; inset: auto 1.25rem 1.25rem auto;
    width: min(27rem, calc(100vw - 2.5rem)); padding: 1rem;
    background: var(--kmd-surface); border: 1px solid var(--kmd-stroke);
    color: var(--kmd-text); border-radius: 10px; box-shadow: 0 .4rem 1.2rem #0007;
  }
  h2 { font-size: 1rem; }
  ol { padding-inline-start: 1.35rem; margin: .65rem 0; }
  li + li { margin-top: .3rem; }
  .actions { display: flex; justify-content: flex-end; gap: .45rem; }
  button { padding: .4rem .7rem; border: 1px solid var(--kmd-stroke); border-radius: 6px; background: var(--kmd-raised); color: inherit; }
</style>
