<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-shell";
  import { publishedReleases } from "../updates";
  import changelog from "../changelog.json";

  const history = changelog as { version: string; date: string; notes: string[] }[];

  const LABEL = /^(New|Improved|Bug Fix): /;
  const COLOURS: Record<string, string> = { "New": "var(--kmd-accent)", "Improved": "#3ea8ff", "Bug Fix": "#2fd28a" };

  type Channel = "early_access" | "stable";
  type Release = { tag_name: string; name: string | null; body: string | null };
  const downloads = "https://kimdog-logistics.com/controller";
  let channel = $state<Channel | null>(null);
  let update = $state<Release | null>(null);
  let busy = $state(false);
  let signed = $state(false);
  let downloadedTag = $state("");
  let action = $state<"download" | "install" | null>(null);
  let status = $state("");
  let error = $state("");

  onMount(() => {
    void Promise.all([
      invoke<{ update_channel: Channel }>("get_setup"),
      invoke<boolean>("signed_updates_enabled"),
    ]).then(([setup, supported]) => {
      signed = supported;
      channel = setup.update_channel;
      void check();
    }).catch((reason) => { error = String(reason); });
  });

  async function check(next?: Channel) {
    if (busy || !channel) return;
    busy = true;
    status = "";
    error = "";
    update = null;
    try {
      if (next && next !== channel) {
        await invoke("save_update_channel", { channel: next });
        channel = next;
        downloadedTag = "";
      }
      const releases = await publishedReleases();
      update = await invoke<Release | null>("select_update", { channel, releases });
      if (!update) status = releases.length ? "No newer release on this channel." : "No releases have been published yet.";
    } catch (reason) {
      error = String(reason);
    } finally { busy = false; }
  }

  async function prepareUpdate(release: Release) {
    action = "download";
    error = "";
    try {
      downloadedTag = await invoke<string>("download_update", { tag: release.tag_name });
    } catch (reason) {
      error = String(reason);
    } finally {
      action = null;
    }
  }

  async function installUpdate(release: Release) {
    if (!window.confirm("Close KimDog Controller and install this update now?")) return;
    action = "install";
    error = "";
    try {
      await invoke("install_update", { tag: release.tag_name });
    } catch (reason) {
      error = String(reason);
      action = null;
    }
  }

  async function viewRelease() {
    const url = downloads;
    try { await open(url); }
    catch (reason) { error = String(reason); }
  }
</script>

<section>
  <h2>Updates</h2>
  <div class="actions">
    <label>Release channel
      <select value={channel ?? ""} disabled={busy || action !== null || !channel}
        onchange={(event) => {
          const next = event.currentTarget.value as Channel;
          event.currentTarget.value = channel ?? "";
          void check(next);
        }}>
        {#if !channel}<option value="">Loading…</option>{/if}
        <option value="early_access">Early Access</option>
        <option value="stable">Stable</option>
      </select>
    </label>
    <button disabled={busy || action !== null || !channel} onclick={() => check()}>{busy ? "Checking…" : "Check for updates"}</button>
  </div>
  {#if update}
    <h3>{update.name || update.tag_name}</h3>
    {#if update.body}<pre aria-label="Release notes">{update.body}</pre>{/if}
    <div class="actions">
      {#if signed}
        {#if downloadedTag === update.tag_name}
          <button disabled={action !== null} onclick={() => installUpdate(update!)}>Quit and install</button>
        {:else}
          <button disabled={action !== null} onclick={() => prepareUpdate(update!)}>Download update</button>
        {/if}
      {/if}
      <button onclick={viewRelease}>Open download page</button>
    </div>
    {#if action === "download"}<p role="status">Downloading and verifying the update…</p>
    {:else if action === "install"}<p role="status">Preparing to close and install…</p>
    {:else if downloadedTag === update.tag_name}<p role="status">Verified and ready to install after you close your game.</p>{/if}
  {:else if status}<p role="status">{status}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if history.length}
    <h3>What has changed</h3>
    {#each history as entry, index (entry.version)}
      <details open={index === 0}>
        <summary>Version {entry.version} · {new Date(entry.date).toLocaleDateString("en-GB")}</summary>
        <ul>{#each entry.notes as note (note)}<li>{#if LABEL.test(note)}<b class="tag" style:--kind={COLOURS[note.match(LABEL)![1]]}>{note.match(LABEL)![1]}</b>{/if}{note.replace(LABEL, "")}</li>{/each}</ul>
      </details>
    {/each}
  {/if}
</section>

<style>
  section { display: grid; gap: 10px; justify-items: start; padding: 18px 20px; border: 1px solid var(--kmd-stroke); border-radius: var(--radius); background: var(--panel); }
  .actions, label { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  pre { max-height: 14rem; max-width: 100%; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
  summary { cursor: pointer; }
  .tag { display: inline-block; margin-right: 8px; padding: 0 9px; border-radius: 999px; font-size: 11px; color: var(--kind); background: color-mix(in srgb, var(--kind) 15%, transparent); border: 1px solid color-mix(in srgb, var(--kind) 40%, transparent); }
  ul { margin: 6px 0; padding-left: 18px; line-height: 1.7; color: var(--kmd-muted); }
</style>
