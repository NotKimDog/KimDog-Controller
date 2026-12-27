<script lang="ts">
  // Looks for a newer release by itself and downloads it. Installing waits for a click.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { findUpdate } from "../updates";
  import { notify } from "../notifications.svelte";

  let { onDetails }: { onDetails: () => void } = $props();

  const EVERY_MS = 6 * 60 * 60 * 1000;

  let tag = $state("");
  let notes = $state("");
  let showNotes = $state(false);
  let ready = $state(false);
  let installing = $state(false);
  let dismissed = $state("");
  let error = $state("");
  let busy = false;

  async function check() {
    if (busy || ready) return;
    busy = true;
    try {
      const newer = await findUpdate();
      if (!newer) return;
      // A development copy must not replace itself with a release.
      if (!import.meta.env.DEV && await invoke<boolean>("signed_updates_enabled")) {
        try {
          await invoke("download_update", { tag: newer.tag_name });
          ready = true;
        } catch { /* Offered through Settings instead. */ }
      }
      notes = newer.body ?? "";
      tag = newer.tag_name;
      notify({ id: `update:${tag}`, icon: "refresh", title: `KimDog Controller ${tag}`, text: ready ? "Downloaded and ready to install" : "A new version is available", page: "settings" });
    } catch {
      // Offline, or the update server is unreachable: try again next time.
    } finally {
      busy = false;
    }
  }

  async function install() {
    if (!window.confirm("Close KimDog Controller and install this update now?")) return;
    installing = true;
    error = "";
    try { await invoke("install_update", { tag }); }
    catch (reason) {
      error = String(reason);
      installing = false;
    }
  }

  onMount(() => {
    void check();
    const timer = window.setInterval(check, EVERY_MS);
    return () => window.clearInterval(timer);
  });
</script>

{#if tag && dismissed !== tag}
  <div class="notice" role="status">
    <span>{error || (ready ? `KimDog Controller ${tag} is downloaded and ready.` : `KimDog Controller ${tag} is available.`)}</span>
    {#if ready}
      <button class="primary" disabled={installing} onclick={install}>{installing ? "Closing…" : "Restart and Update"}</button>
    {:else}
      <button class="primary" onclick={onDetails}>View Update</button>
    {/if}
    {#if notes}<button aria-expanded={showNotes} onclick={() => showNotes = !showNotes}>What's New</button>{/if}
    <button onclick={() => dismissed = tag}>Later</button>
    {#if showNotes}<p>{notes}</p>{/if}
  </div>
{/if}

<style>
  .notice { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; padding: 9px 16px; border-bottom: 1px solid var(--kmd-stroke); background: var(--kmd-surface); }
  span { flex: 1; min-width: 0; }
  p { width: 100%; margin: 0; white-space: pre-line; color: var(--kmd-muted); font-size: 13px; line-height: 1.7; }
</style>
