<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Spinner from "../components/Spinner.svelte";
  import { privacy } from "../privacy.svelte";

  type Summary = {
    baseModel: string | null; rim: string | null; preset: string | null; values: [string, number][];
    controllers: { name: string; buttons: number; connected: string | null }[];
    lights: boolean; stalks: boolean; presets: { name: string; model: string | null }[];
  };
  type Choice = { id: string; name: string; model: string | null; own: boolean; favourite: boolean };
  const MAX_PRESETS = 50;
  type Opened = { path: string; fileName: string; appVersion: string; baseHere: string | null; summary: Summary };
  type Parts = { base: boolean; buttons: boolean; lights: boolean; stalks: boolean };

  let mine = $state<Summary | null>(null);
  let incoming = $state<Opened | null>(null);
  let sharing = $state<Parts>({ base: true, buttons: true, lights: true, stalks: false });
  let loading = $state<Parts>({ base: true, buttons: true, lights: true, stalks: true });
  let useNow = $state(false);
  let busy = $state<"" | "export" | "online" | "open" | "apply">("");
  let name = $state("");
  let link = $state("");
  let pasted = $state("");
  let online = $state("");
  let choices = $state<Choice[]>([]);
  let picked = $state<string[]>([]);
  let search = $state("");
  let officialToo = $state(false);
  let wanted = $state<number[]>([]);

  // Favourites, then your own, then the rest, each under the base it was made for.
  let groups = $derived.by(() => {
    const words = search.trim().toLowerCase();
    const shown = choices
      .filter((item) => (officialToo || item.own || item.favourite || picked.includes(item.id))
        && (!words || `${item.name} ${item.model ?? ""}`.toLowerCase().includes(words)))
      .sort((a, b) => Number(b.favourite) - Number(a.favourite) || Number(b.own) - Number(a.own) || a.name.localeCompare(b.name));
    const byModel = new Map<string, Choice[]>();
    for (const item of shown) {
      const model = item.model ?? "Any Base";
      byModel.set(model, [...(byModel.get(model) ?? []), item]);
    }
    return [...byModel].sort(([a], [b]) => a.localeCompare(b));
  });

  function pickAll(items: Choice[]) {
    const ids = items.map((item) => item.id);
    picked = ids.every((id) => picked.includes(id))
      ? picked.filter((id) => !ids.includes(id))
      : [...new Set([...picked, ...ids])].slice(0, MAX_PRESETS);
  }
  let saved = $state("");
  let results = $state<string[]>([]);
  let error = $state("");

  // The settings worth showing at a glance.
  const labels: Record<string, string> = {
    maximumSteeringAngle: "Steering Range", maximumGameSteeringAngle: "In-Game Range",
    maximumTorque: "Torque Limit", gameForceFeedbackStrength: "Game Force Feedback",
  };

  onMount(() => {
    void refresh();
    void invoke<Choice[]>("list_shareable_presets").then((list) => choices = list).catch((reason) => { error = String(reason); });
    const timer = window.setInterval(refresh, 2000);
    return () => window.clearInterval(timer);
  });

  async function refresh() {
    try { mine = await invoke<Summary>("get_share_info"); }
    catch (reason) { error = String(reason); }
  }

  const mappingCount = (summary: Summary) => summary.controllers.reduce((total, item) => total + item.buttons, 0);
  const headline = (values: [string, number][]) => values
    .filter(([key]) => labels[key])
    .map(([key, value]) => `${labels[key]} ${value}${key.includes("Angle") ? "°" : "%"}`)
    .join(" · ");

  async function share() {
    if (!mine) return;
    busy = "export"; error = ""; saved = "";
    try {
      const path = await invoke<string | null>("export_setup", { parts: chosenParts(mine), presetIds: picked });
      if (path) saved = path;
    } catch (reason) { error = String(reason); }
    finally { busy = ""; }
  }

  function chosenParts(summary: Summary): Parts {
    return {
      base: sharing.base && !!summary.preset,
      buttons: sharing.buttons && summary.controllers.length > 0,
      lights: sharing.lights,
      stalks: sharing.stalks,
    };
  }

  async function saveOnline(withLink: boolean) {
    if (!mine) return;
    busy = "online"; error = ""; online = ""; link = "";
    try {
      const made = await invoke<string | null>("save_setup_online", {
        parts: chosenParts(mine),
        presetIds: picked,
        name: name.trim() || mine.preset || "My Setup",
        share: withLink,
      });
      link = made ?? "";
      online = made ? "Link ready. Send it to your friend." : "Saved to your account.";
    } catch (reason) { error = String(reason); }
    finally { busy = ""; }
  }

  async function copyLink() {
    try { await navigator.clipboard.writeText(link); online = "Copied."; }
    catch { online = "Select the link and copy it."; }
  }

  async function openFile(fromLink = false) {
    busy = "open"; error = ""; results = [];
    try {
      const opened = fromLink
        ? await invoke<Opened>("open_shared_setup", { link: pasted })
        : await invoke<Opened | null>("open_setup");
      if (opened) {
        incoming = opened;
        useNow = false;
        loading = { base: true, buttons: true, lights: true, stalks: true };
        wanted = opened.summary.presets.map((_, index) => index);
      }
    } catch (reason) { error = String(reason); }
    finally { busy = ""; }
  }

  async function apply() {
    if (!incoming) return;
    busy = "apply"; error = "";
    const { summary } = incoming;
    try {
      results = await invoke<string[]>("apply_setup", {
        path: incoming.path,
        parts: {
          base: loading.base && !!summary.preset,
          buttons: loading.buttons && summary.controllers.length > 0,
          lights: loading.lights && summary.lights,
          stalks: loading.stalks && summary.stalks,
        },
        useNow,
        presets: wanted,
      });
      incoming = null;
      await refresh();
    } catch (reason) { error = String(reason); }
    finally { busy = ""; }
  }
</script>

<div class="page">
  <header>
    <h1>Share Setup</h1>
    <p>Save your base settings and button maps to one file, send it to a friend, and they load it here.</p>
  </header>
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}

  <section class="card">
    <h2>Save Mine</h2>
    {#if mine}
      <label class="part">
        <input type="checkbox" bind:checked={sharing.base} disabled={!mine.preset} />
        <span><b>Base Settings</b>
          <small>{mine.preset ? `${mine.baseModel} · ${mine.preset} · ${headline(mine.values)}` : "Connect your wheelbase to include its settings."}</small></span>
      </label>
      <label class="part">
        <input type="checkbox" bind:checked={sharing.buttons} disabled={!mine.controllers.length} />
        <span><b>Button Maps</b>
          <small>{mine.controllers.length ? mine.controllers.map((item) => `${item.name}: ${item.buttons}`).join(" · ") : "No buttons are mapped yet."}</small></span>
      </label>
      <label class="part">
        <input type="checkbox" bind:checked={sharing.lights} />
        <span><b>Rim Lights</b><small>{mine.rim ? `${mine.rim}: ` : ""}RPM, button colours and animations.</small></span>
      </label>
      <label class="part">
        <input type="checkbox" bind:checked={sharing.stalks} />
        <span><b>Indicator Stalk Keys</b><small>Only useful if they have stalks too.</small></span>
      </label>
      <details class="picker">
        <summary><b>More Base Presets</b> <small>{picked.length ? `${picked.length} chosen` : "Pick Any, for Any Base"}</small></summary>
        <input type="search" bind:value={search} placeholder="Search presets or a base, such as R5" aria-label="Search Presets" />
        <label class="part"><input type="checkbox" bind:checked={officialToo} /><span>Show the presets that came with MOZA too</span></label>
        <div class="list">
          {#each groups as [model, items] (model)}
            <div class="group">
              <b>{model}</b>
              <button type="button" onclick={() => pickAll(items)}>{items.every((item) => picked.includes(item.id)) ? "Clear" : "Select All"}</button>
            </div>
            {#each items as item (item.id)}
              <label class="part">
                <input type="checkbox" bind:group={picked} value={item.id} disabled={picked.length >= MAX_PRESETS && !picked.includes(item.id)} />
                <span>{item.favourite ? "★ " : ""}{item.name}</span>
              </label>
            {/each}
          {:else}
            <p>No presets match.</p>
          {/each}
        </div>
      </details>
      <label class="field">Name It
        <input type="text" bind:value={name} maxlength="100" placeholder={mine.preset ?? "My Setup"} />
      </label>
      <div class="actions">
        <button class="primary" onclick={() => saveOnline(true)} disabled={!!busy} aria-busy={busy === "online"}>Create Share Link</button>
        <button onclick={() => saveOnline(false)} disabled={!!busy}>Save to My Account</button>
        <button onclick={share} disabled={!!busy} aria-busy={busy === "export"}>Save setup file…</button>
      </div>
      {#if link}
        <div class="actions">
          <input type="text" readonly value={privacy.text(link)} aria-label="Share Link" onfocus={(event) => event.currentTarget.select()} />
          <button onclick={copyLink}>Copy Link</button>
        </div>
      {/if}
      {#if online}<p role="status">{online}</p>{/if}
      {#if saved}<p role="status">Saved to {privacy.text(saved)}. Send them that file.</p>{/if}
    {:else}<Spinner />{/if}
  </section>

  <section class="card">
    <h2>Load a Shared Setup</h2>
    <p>Your current settings are backed up first, so Settings can put them back.</p>
    <label class="field">Open a Shared Link
      <input type="text" bind:value={pasted} placeholder="https://kimdog-logistics.com/controller/share/…" />
    </label>
    <div class="actions">
      <button class="primary" onclick={() => openFile(true)} disabled={!!busy || !pasted.trim()} aria-busy={busy === "open"}>Open Link</button>
      <button onclick={() => openFile()} disabled={!!busy}>Open setup file…</button>
    </div>

    {#if incoming}
      {@const summary = incoming.summary}
      <h3>{incoming.fileName}</h3>
      <p>Made with KimDog Controller {incoming.appVersion}{summary.baseModel ? ` · ${summary.baseModel}` : ""}{summary.rim ? ` · ${summary.rim}` : ""}</p>
      {#if summary.preset}
        <label class="part">
          <input type="checkbox" bind:checked={loading.base} />
          <span><b>Base Settings · {summary.preset}</b><small>{headline(summary.values)}</small></span>
        </label>
        {#if loading.base && incoming.baseHere && summary.baseModel !== incoming.baseHere}
          <p class="error">These were made on a {summary.baseModel}, and yours is a {incoming.baseHere}. Check the torque limit before driving.</p>
        {/if}
        {#if loading.base}
          <label class="part indent">
            <input type="checkbox" bind:checked={useNow} />
            <span><b>Use on My Base Straight Away</b><small>Changes how hard the wheel pushes. Keep clear of the rim when you apply.</small></span>
          </label>
        {/if}
      {/if}
      {#if summary.presets.length}
        <p><b>Base Presets</b></p>
        {#each summary.presets as item, index (index)}
          <label class="part">
            <input type="checkbox" bind:group={wanted} value={index} />
            <span><b>{item.name}</b><small>{item.model ?? "Any Base"}</small></span>
          </label>
        {/each}
      {/if}
      {#if summary.controllers.length}
        <label class="part">
          <input type="checkbox" bind:checked={loading.buttons} />
          <span><b>Button Maps · {mappingCount(summary)} buttons</b>
            {#each summary.controllers as item (item.name)}
              <small>{item.name} → {item.connected ?? "not connected, will be skipped"}</small>
            {/each}
            <small>Replaces the maps on those controllers. A different base or rim numbers some buttons differently, so check them after.</small></span>
        </label>
      {/if}
      {#if summary.lights}
        <label class="part"><input type="checkbox" bind:checked={loading.lights} /><span><b>Rim Lights</b></span></label>
      {/if}
      {#if summary.stalks}
        <label class="part"><input type="checkbox" bind:checked={loading.stalks} /><span><b>Indicator Stalk Keys</b></span></label>
      {/if}
      <div class="actions">
        <button onclick={() => (incoming = null)} disabled={!!busy}>Cancel</button>
        <button class="primary" onclick={apply} disabled={!!busy} aria-busy={busy === "apply"}>Load These Settings</button>
      </div>
    {/if}
    {#if results.length}
      <ul role="status">{#each results as line}<li>{line}</li>{/each}</ul>
    {/if}
  </section>
</div>

<style>
  h1 { margin: 0; }
  h3 { margin: 16px 0 0; }
  p { color: var(--kmd-muted); margin-top: 4px; }
  .card { margin-top: 10px; }
  .field { display: grid; gap: 6px; margin: 12px 0; }
  .field input, .actions input { min-width: 0; padding: 9px 12px; border: 1px solid var(--kmd-border, #333); border-radius: 8px; background: transparent; color: inherit; font: inherit; }
  .actions input { flex: 1; }
  .picker { margin: 12px 0; }
  .picker summary { cursor: pointer; }
  .picker input[type="search"] { width: 100%; margin-top: 10px; padding: 9px 12px; border: 1px solid var(--kmd-border, #333); border-radius: 8px; background: transparent; color: inherit; font: inherit; }
  .list { max-height: 320px; overflow-y: auto; }
  .group { display: flex; justify-content: space-between; align-items: center; margin-top: 12px; }
  .part { display: flex; align-items: flex-start; gap: 10px; margin: 10px 0; }
  .part span { display: grid; gap: 2px; }
  .part small { color: var(--kmd-muted); }
  .indent { margin-inline-start: 28px; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; }
  .error { color: var(--kmd-warning); }
</style>
