<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Settings = { enabled: boolean; device: string; device_name: string; source_buttons: number[]; output_buttons: number[] };
  type View = {
    settings: Settings;
    devices: { id: string; name: string }[];
    last_press: { sequence: number; device: string; button: number } | null;
    gear: number | null;
    conflict: boolean;
    status: string;
  };

  let { platform }: { platform: string | undefined } = $props();
  const linux = $derived(platform === "Linux");
  const supported = $derived(linux || platform === "Windows");
  const output = $derived(linux ? "Virtual controller" : "vJoy");
  const buttonLimit = $derived(linux ? 56 : 128);
  const gears = ["Reverse", "Gear 1", "Gear 2", "Gear 3", "Gear 4", "Gear 5", "Gear 6", "Gear 7"];
  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let binding = $state<number | null>(null);
  let after = 0;
  let busy = $state(false);
  let pending = false;
  let saved = $state("");
  let error = $state("");

  async function refresh() {
    if (pending) return;
    pending = true;
    try {
      view = await invoke<View>("get_shifter");
      draft ??= $state.snapshot(view.settings);
      if (linux && draft.device && !view.devices.some((device) => device.id === draft?.device)) {
        const normalize = (name: string) => name.toLowerCase().replace(/^gudsen /, "").replace(/^moza /, "");
        const savedName = normalize(draft.device_name);
        const matches = view.devices.filter((device) => savedName && normalize(device.name) === savedName);
        if (matches.length === 1) selectDevice(matches[0].id);
      }
      const press = view.last_press;
      if (binding !== null && press && press.sequence > after) {
        after = press.sequence;
        if (press.device === draft.device) {
          draft.source_buttons[binding] = press.button;
          binding = null;
        }
      }
    } catch (reason) {
      error = String(reason);
    } finally {
      pending = false;
    }
  }

  function selectDevice(id: string) {
    if (!draft) return;
    draft.device = id;
    draft.device_name = view?.devices.find((device) => device.id === id)?.name ?? "";
    binding = null;
    saved = "";
  }

  function applyHgp() {
    if (!draft) return;
    const devices = view?.devices.filter((device) => /\bHGP\b/i.test(device.name)) ?? [];
    if (devices.length === 1 && (!draft.device || (linux && !view?.devices.some((device) => device.id === draft?.device)))) selectDevice(devices[0].id);
    draft.source_buttons = [5, 6, 7, 8, 9, 10, 11, 12];
    draft.output_buttons = [8, 1, 2, 3, 4, 5, 6, 7];
    binding = null;
    saved = "";
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!draft || busy) return;
    busy = true;
    error = "";
    saved = "";
    binding = null;
    try {
      const settings = $state.snapshot(draft);
      settings.source_buttons = settings.source_buttons.map((button) => button || 0);
      settings.output_buttons = settings.output_buttons.map((button) => button || 0);
      await invoke("save_shifter", { settings });
      saved = "Shifter settings saved.";
      await refresh();
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    if (!supported) return;
    void refresh();
    const timer = window.setInterval(refresh, 65);
    return () => window.clearInterval(timer);
  });
</script>

<div class="page">
  <header><h1>Shifter</h1><p>Map reverse and gears 1–7 to buttons on {linux ? "KimDog Virtual Controller" : "vJoy Device 1"}.</p></header>
  {#if !supported}
    <p>vJoy shifter output is available on Windows and Linux.</p>
  {:else if draft && view}
    <form onsubmit={save}>
      <section class="card">
        <div class="row">
          <label>Physical shifter
            <select value={draft.device} onchange={(event) => selectDevice(event.currentTarget.value)}>
              <option value="">Choose a connected controller</option>
              {#if draft.device && !view.devices.some((device) => device.id === draft?.device)}
                <option value={draft.device}>{draft.device_name || "Saved controller"} · disconnected</option>
              {/if}
              {#each view.devices as device (device.id)}<option value={device.id}>{device.name}</option>{/each}
            </select>
          </label>
          <button type="button" onclick={applyHgp}>Use MOZA HGP layout</button>
        </div>
        <label><input type="checkbox" bind:checked={draft.enabled} /> Enable {linux ? "virtual controller" : "vJoy"} gear output</label>
        <p>Live gear: {view.conflict ? "Conflicting inputs" : view.gear === null ? "Neutral or disconnected" : gears[view.gear]} · {view.status}</p>
      </section>

      <section class="card">
        <div class="gear-grid">
          <strong>Gear</strong><strong>Physical button</strong><strong>{output} button</strong><span></span>
          {#each gears as gear, index (gear)}
            <span>{gear}</span>
            <input type="number" min="0" max="128" bind:value={draft.source_buttons[index]} aria-label={gear + " physical button"} />
            <input type="number" min="0" max={buttonLimit} bind:value={draft.output_buttons[index]} aria-label={gear + " " + output + " button"} />
            <button type="button" disabled={!draft.device} onclick={() => {
              after = view?.last_press?.sequence ?? 0;
              binding = binding === index ? null : index;
            }}>{binding === index ? "Cancel capture" : "Capture button"}</button>
          {/each}
        </div>
        {#if binding !== null}<p role="status">Return the shifter to neutral, then select {gears[binding]}.</p>{/if}
        <p>Use 0 for unassigned. Gear mappings take priority over other mappings to the same output button.</p>
      </section>
      <button class="primary" disabled={busy}>Save shifter settings</button>
    </form>
  {:else if !error}
    <p>Looking for connected controllers…</p>
  {/if}
  {#if saved}<p role="status">{saved}</p>{/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
</div>

<style>
  .page { padding: clamp(20px, 3vw, 44px); max-width: 940px; margin-inline: auto; }
  h1 { font-size: 28px; }
  p { color: var(--kmd-muted); margin-top: 6px; }
  header { margin-bottom: 16px; }
  form, .card { display: grid; gap: 12px; }
  form { justify-items: start; }
  .card { width: 100%; padding: 16px; background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); }
  .row, label { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .gear-grid { display: grid; align-items: center; grid-template-columns: 1fr 1fr 1fr auto; gap: 8px 12px; }
  input[type="number"] { width: 5rem; }
  input, select, button { color: inherit; accent-color: var(--kmd-accent); }
  input[type="number"], select, button { padding: 6px 9px; background: var(--kmd-raised); border: 1px solid var(--kmd-stroke); border-radius: 6px; }
  button:disabled { opacity: .55; }
  .primary { background: var(--kmd-accent); color: var(--kmd-canvas); }
  .error { color: var(--kmd-warning); }
</style>
