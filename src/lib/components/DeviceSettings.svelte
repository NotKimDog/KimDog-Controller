<script lang="ts">
  import { briefly } from "../briefly.svelte";
  import { typed } from "../typed-value";
  // Settings stored on the hardware itself. Read only when asked.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";
  import Spinner from "./Spinner.svelte";
  import InfoTip from "./InfoTip.svelte";
  import { settingsRead, type Found, type Setting } from "../rig-cache.svelte";

  // `auto` reads on opening; `skip` leaves out settings shown elsewhere, and
  // `only` shows just some of them, with nothing at all if the device has none.
  let { id, auto = false, skip, only }: { id: string; auto?: boolean; skip?: RegExp; only?: RegExp } = $props();

  // What was read before shows straight away. Each device gets its own component.
  // svelte-ignore state_referenced_locally
  let found = $state<Found | null>(settingsRead[id] ? structuredClone(settingsRead[id]) : null);
  // Counts changes made here, so a slower read cannot undo one.
  let changes = 0;
  let busy = $state("");
  let calibrating = $state("");
  let error = $state("");
  let saved = $state("");
  briefly(() => saved, () => saved = "");

  const shown = $derived(found?.settings.filter((setting) => !skip?.test(setting.key) && (only?.test(setting.key) ?? true)) ?? []);
  const hex = (value: number) => `#${value.toString(16).padStart(6, "0")}`;
  const groups = $derived([...new Set(shown.map((setting) => setting.group))]);
  onMount(() => { if (auto) void (found ? refresh() : read()); });
  const fill = (setting: Setting) => `${((setting.value ?? setting.min) - setting.min) / (setting.max - setting.min) * 100}%`;

  // The number follows a slider while it is dragged. The device is written on release.
  let dragged = $state<{ key: string; value: number } | null>(null);
  const moved = (setting: Setting) => dragged?.key === setting.key ? { ...setting, value: dragged.value } : setting;

  async function read() {
    busy = "read"; error = ""; saved = "";
    try { keep(await invoke<Found>("read_device_settings", { id })); }
    catch (reason) { error = String(reason); }
    finally { busy = ""; }
  }

  function keep(next: Found) {
    settingsRead[id] = next;
    found = structuredClone(next);
  }

  // Quietly, for changes made elsewhere. What is shown stays if this fails.
  async function refresh() {
    const before = changes;
    try {
      const next = await invoke<Found>("read_device_settings", { id });
      if (before === changes && !busy) keep(next);
    } catch { /* Read Again says why. */ }
  }

  async function write(setting: Setting, value: number, input: HTMLInputElement | HTMLSelectElement) {
    const before = setting.value;
    if (setting.warning && !window.confirm(setting.warning)) {
      input.value = String(before);
      return;
    }
    busy = setting.key; error = ""; saved = "";
    changes += 1;
    try {
      setting.value = await invoke<number>("write_device_setting", { id, key: setting.key, value });
      saved = `${setting.label} saved on the device.`;
      if (found) settingsRead[id] = $state.snapshot(found);
    } catch (reason) {
      error = String(reason);
      input.value = String(before);
    } finally { busy = ""; }
  }

  async function preview() {
    busy = "preview"; error = ""; saved = "";
    try { await invoke("preview_startup_tune", { id }); }
    catch (reason) { error = String(reason); }
    finally { busy = ""; }
  }

  async function calibrate(name: string, start: boolean, how = "") {
    if (start && !window.confirm(`Calibrate the ${name.toLowerCase()}? ${how} This replaces its saved calibration.`)) return;
    busy = name; error = ""; saved = "";
    try {
      await invoke("calibrate_device", { id, name, start });
      calibrating = start ? name : "";
      if (!start) { saved = `${name} calibration saved.`; await read(); }
    } catch (reason) { error = String(reason); }
    finally { busy = ""; }
  }
</script>

{#if !only || shown.length}
<section class="panel">
  <div class="head">
    <h2>Settings on the Device</h2>
    <button onclick={read} disabled={!!busy || !!calibrating} aria-busy={busy === "read"}>{found ? "Read Again" : "Read Settings"}</button>
  </div>
  <p>These are stored on the hardware, so every game gets them. A change is written as soon as you make it.</p>
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if saved}<p role="status">{saved}</p>{/if}
  {#if busy === "read"}<Spinner label="Asking the device…" />{/if}

  {#if found}
    {#if found.calibrations.length && !only}
      <div class="calibrations">
        {#each found.calibrations as [name, how] (name)}
          {#if calibrating === name}
            <div class="running"><span>{how}</span>
              <button class="primary" onclick={() => calibrate(name, false)} disabled={!!busy}>Done</button></div>
          {:else}
            <button onclick={() => calibrate(name, true, how)} disabled={!!busy || !!calibrating}>Calibrate {name}</button>
          {/if}
        {/each}
      </div>
    {/if}
    <div class="groups">
      {#each groups as group (group)}
        <fieldset disabled={!!busy || !!calibrating}>
          <legend>{group}</legend>
          {#each shown.filter((setting) => setting.group === group) as setting (setting.key)}
            {#if setting.value === null}
              <p class="unknown"><span>{setting.label}</span><span>Unrecognised value, left alone</span></p>
            {:else if setting.readonly}
              <p class="unknown"><span>{setting.label}</span><span>{setting.value ? "Connected" : "Nothing connected"}</span></p>
            {:else if setting.colour}
              <label class="choice"><span>{setting.label}<InfoTip setting={setting.key} label={setting.label} /></span>
                <input type="color" value={hex(setting.value)} onchange={(event) => write(setting, parseInt(event.currentTarget.value.slice(1), 16), event.currentTarget)} /></label>
            {:else if setting.choices.length}
              <label class="choice"><span>{setting.label}<InfoTip setting={setting.key} label={setting.label} /></span>
                <select value={String(setting.value)} onchange={(event) => write(setting, Number(event.currentTarget.value), event.currentTarget)}>
                  {#each setting.choices as choice (choice.value)}<option value={String(choice.value)}>{choice.label}</option>{/each}
                </select></label>
              {#if setting.key === "startupTune"}<button type="button" onclick={preview} disabled={!!busy}>Play This Tune</button>{/if}
            {:else}
              <label class="slider"><span><span>{setting.label}<InfoTip setting={setting.key} label={setting.label} /></span><output use:typed>{moved(setting).value}{setting.unit}</output></span>
                <input type="range" min={setting.min} max={setting.max} step={setting.step} value={setting.value}
                  style="--fill:{fill(moved(setting))}"
                  oninput={(event) => dragged = { key: setting.key, value: Number(event.currentTarget.value) }}
                  onchange={async (event) => { await write(setting, Number(event.currentTarget.value), event.currentTarget); dragged = null; }} /></label>
            {/if}
          {/each}
        </fieldset>
      {/each}
    </div>
  {/if}
</section>
{/if}

<style>
  .panel { padding: 18px 20px; border: 1px solid var(--kmd-stroke); border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); margin-bottom: 14px; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  h2 { font-size: 15px; }
  p { color: var(--kmd-muted); margin: 8px 0; font-size: 13px; }
  .error { color: var(--kmd-warning); }
  .calibrations { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0; }
  .running { display: flex; align-items: center; gap: 12px; width: 100%; padding: 10px 14px; border: 1px solid var(--kmd-accent); border-radius: 8px; font-size: 13px; }
  .groups { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 260px), 1fr)); gap: 14px; }
  fieldset { display: grid; gap: 12px; align-content: start; min-width: 0; margin: 0; padding: 12px 14px; border: 1px solid var(--kmd-stroke); border-radius: 8px; }
  legend { padding: 0 6px; font-size: 11px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--kmd-muted); }
  label { display: grid; gap: 6px; font-size: 13px; }
  .slider > span, .unknown { display: flex; justify-content: space-between; gap: 10px; }
  .unknown { margin: 0; }
  output { font-family: var(--font-numeric); }
</style>
