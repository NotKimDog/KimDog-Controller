<script lang="ts">
  import { typed } from "../typed-value";
  import DeviceHeader from "../components/DeviceHeader.svelte";
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Settings = { enabled: boolean; device: string; device_name: string; source_buttons: number[]; output_buttons: number[]; blip: boolean; blip_percent: number; blip_ms: number };
  type View = {
    settings: Settings;
    devices: { id: string; name: string }[];
    last_press: { sequence: number; device: string; button: number } | null;
    gear: number | null;
    conflict: boolean;
    status: string;
  };

  import HardwarePanel from "../components/HardwarePanel.svelte";
  let { platform }: { platform: string | undefined } = $props();
  let tab = $state("device");
  const linux = $derived(platform === "Linux");
  const supported = $derived(linux || platform === "Windows");
  const output = $derived(linux ? "Virtual Controller" : "vJoy");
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

  // The blip applies as soon as it is changed. The saved gear mapping is sent
  // with it, so edits not yet saved on the other tab stay unsaved.
  const PRESETS = [["Short", 150], ["Full", 500], ["Long", 900]] as const;
  const blipPercent = $derived(draft?.blip_percent || 80);
  const blipTime = $derived(draft?.blip_ms || 300);

  async function setBlip(change: Partial<Settings>) {
    if (!draft || !view) return;
    const blip = { blip: draft.blip, blip_percent: blipPercent, blip_ms: blipTime, ...change };
    Object.assign(draft, blip);
    error = "";
    try {
      await invoke("save_shifter", { settings: { ...$state.snapshot(view.settings), ...blip } });
      await refresh();
    } catch (reason) {
      error = String(reason);
    }
  }

  const slid = (value: number, min: number, max: number) => `${(value - min) / (max - min) * 100}%`;

  onMount(() => {
    if (!supported) return;
    void refresh();
    const timer = every(65, refresh);
    return () => timer();
  });
</script>

{#snippet blipCard()}
  {#if draft && view}
    <section class="card blip">
      <h2>Throttle Blip</h2>
      <label class="line"><span>Auto Downshift Throttle Blip</span>
        <span>{draft.blip ? "On" : "Off"} <input type="checkbox" checked={draft.blip} onchange={(event) => setBlip({ blip: event.currentTarget.checked })} /></span></label>
      <label class="slider"><span class="line">Blip Output<output use:typed>{blipPercent}%</output></span>
        <input type="range" min="0" max="100" value={blipPercent} disabled={!draft.blip} style="--fill:{slid(blipPercent, 0, 100)}"
          oninput={(event) => draft && (draft.blip_percent = Number(event.currentTarget.value))}
          onchange={(event) => setBlip({ blip_percent: Number(event.currentTarget.value) })} /></label>
      <label class="slider"><span class="line">Blip Duration<output use:typed>{blipTime} ms</output></span>
        <input type="range" min="100" max="1000" step="10" value={blipTime} disabled={!draft.blip} style="--fill:{slid(blipTime, 100, 1000)}"
          oninput={(event) => draft && (draft.blip_ms = Number(event.currentTarget.value))}
          onchange={(event) => setBlip({ blip_ms: Number(event.currentTarget.value) })} /></label>
      <div class="line">
        {#each PRESETS as [name, ms] (name)}
          <button type="button" disabled={!draft.blip} aria-pressed={blipTime === ms} onclick={() => setBlip({ blip_ms: ms })}>{name}</button>
        {/each}
      </div>
      <p>Raises the {output} throttle for a moment when you drop one gear. It needs your gears captured on the {linux ? "Virtual Output" : "vJoy output"} tab, {output} pedal output on and your game using that throttle. Some online games do not allow input assists.</p>
    </section>
  {/if}
{/snippet}

<div class="page wide device-page">
  <DeviceHeader title="Shifter" kind="shifter" />
  <div class="tabs" role="tablist">
    <button type="button" role="tab" aria-selected={tab === "device"} class:active={tab === "device"} onclick={() => tab = "device"}>Device</button>
    <button type="button" role="tab" aria-selected={tab === "output"} class:active={tab === "output"} onclick={() => tab = "output"}>{linux ? "Virtual Output" : "vJoy output"}</button>
  </div>
  {#if tab === "device"}
    <HardwarePanel kind="shifter" gear={view?.gear ?? null} extra={supported ? blipCard : undefined} />
  {:else if !supported}
    <p>vJoy shifter output is available on Windows and Linux.</p>
  {:else if draft && view}
    <form class="vjoy" onsubmit={save}>
      <div class="vjoy-cols two">
        <section class="card">
          <div class="head"><h2>Gear Output</h2></div>
          <output class="vjoy-big">{view.conflict ? "!" : view.gear === null ? "N" : view.gear === 0 ? "R" : view.gear}</output>
          <p>{view.conflict ? "Conflicting Inputs" : view.gear === null ? "Neutral or Disconnected" : gears[view.gear]}</p>
          <label class="vjoy-field">Physical Shifter
            <select value={draft.device} onchange={(event) => selectDevice(event.currentTarget.value)}>
              <option value="">Choose a Connected Controller</option>
              {#if draft.device && !view.devices.some((device) => device.id === draft?.device)}
                <option value={draft.device}>{draft.device_name || "Saved Controller"} · disconnected</option>
              {/if}
              {#each ordered("devices", view.devices, (device) => device.name) as device (device.id)}<option value={device.id}>{device.name}</option>{/each}
            </select>
          </label>
          <div class="vjoy-row"><button type="button" onclick={applyHgp}>Use MOZA HGP Layout</button></div>
        </section>

        <section class="card">
          <div class="head"><h2>Gear Mapping</h2></div>
          <div class="gear-grid">
            <strong>Gear</strong><strong>Physical Button</strong><strong>{output} button</strong><span></span>
            {#each gears as gear, index (gear)}
              <span class="gear" class:on={view.gear === index}>{gear}</span>
              <input type="number" min="0" max="128" bind:value={draft.source_buttons[index]} aria-label={gear + " Physical Button"} />
              <input type="number" min="0" max={buttonLimit} bind:value={draft.output_buttons[index]} aria-label={gear + " " + output + " button"} />
              <button type="button" disabled={!draft.device} onclick={() => {
                after = view?.last_press?.sequence ?? 0;
                binding = binding === index ? null : index;
              }}>{binding === index ? "Cancel Capture" : "Capture Button"}</button>
            {/each}
          </div>
          {#if binding !== null}<p role="status">Return the shifter to neutral, then select {gears[binding]}.</p>{/if}
          <p>Use 0 for unassigned. Gear mappings take priority over other mappings to the same output button.</p>
        </section>
      </div>
      <div class="vjoy-foot">
        <label class="vjoy-toggle"><input type="checkbox" bind:checked={draft.enabled} /> Enable {linux ? "virtual controller" : "vJoy"} gear output</label>
        <div class="state">
          <p>{view.status}</p>
          {#if saved}<p role="status">{saved}</p>{/if}
          {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
        </div>
        <button class="primary" disabled={busy}>Save Shifter Settings</button>
      </div>
    </form>
  {:else if !error}
    <Spinner label="Looking for connected controllers…" />
  {/if}
  {#if tab === "device" && saved}<p role="status">{saved}</p>{/if}
  {#if error && (tab === "device" || !draft)}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
</div>

<style>
  p { margin: 0; color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
  .gear-grid { display: grid; align-items: center; grid-template-columns: minmax(90px, 1fr) 1fr 1fr auto; gap: 8px 12px; }
  .gear-grid strong { color: var(--kmd-muted); font-size: 11px; letter-spacing: 0.06em; text-transform: uppercase; }
  .gear { padding: 6px 10px; border-radius: 6px; font-weight: 700; }
  .gear.on { background: color-mix(in srgb, var(--kmd-accent-1) 35%, transparent); }
  input[type="number"] { width: 100%; }
  .blip { display: grid; gap: 16px; }
  .blip .line { display: flex; justify-content: space-between; align-items: center; flex-wrap: nowrap; gap: 10px; }
  .blip .slider { display: grid; gap: 6px; }
  .blip output { font-family: var(--font-numeric); }
  .blip button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .blip p { font-size: 12.5px; margin: 0; }
</style>
