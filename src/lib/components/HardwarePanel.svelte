<script lang="ts">
  // What is stored on the pedals, handbrake or shifter itself, next to live input.
  import { onMount, type Snippet } from "svelte";
  import { keep, recall } from "../page-cache";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";
  import { repeat } from "../ui.svelte";
  import DeviceSettings from "./DeviceSettings.svelte";
  import DeviceArt from "./DeviceArt.svelte";
  import DeviceCurve from "./DeviceCurve.svelte";
  import Spinner from "./Spinner.svelte";

  type Kind = "pedals" | "handbrake" | "shifter";
  type Setting = { key: string; value: number | null; min: number; max: number; warning: string | null };
  type Found = { settings: Setting[]; calibrations: [string, string][] };
  type Device = { id: string; kind: string; manufacturer: string; name: string; connected: boolean };
  // `live` is percent per pedal (throttle, brake, clutch) or the lever. `gear` 0 is reverse.
  // `extra` sits at the top of the shifter's right-hand column.
  let { kind, live = [], gear = null, extra }: { kind: Kind; live?: (number | null)[]; gear?: number | null; extra?: Snippet } = $props();

  const HISTORY_MS = 5000;
  const COLOURS = ["var(--kmd-live)", "var(--kmd-warning)", "var(--kmd-accent)"];
  // Gear positions on the gate, reverse first.
  const GATE: [string, number, number][] = [["R", 20, 20], ["1", 60, 20], ["2", 60, 100], ["3", 100, 20], ["4", 100, 100], ["5", 140, 20], ["6", 140, 100], ["7", 180, 20]];

  let device = $state<Device | null>(null);
  let found = $state<Found | null>(null);
  let looked = $state(false);
  // What this page showed last time.
  // svelte-ignore state_referenced_locally (each page has its own panel, of one kind)
  const last = recall<{ device: Device; found: Found }>(`panel:${kind}`);
  if (last) { device = last.device; found = last.found; looked = true; }
  $effect(() => { if (device && found) keep(`panel:${kind}`, { device, found }); });
  // Kept settings are shown first, then read again from the device once.
  let stale = !!last;
  let busy = $state(false);
  let calibrating = $state("");
  let error = $state("");
  let message = $state("");
  let history = $state.raw<{ at: number; values: (number | null)[] }[]>([]);
  let peak = $state(0);

  const sections = $derived(kind === "pedals"
    ? [["Clutch", "clutch", 2], ["Brake", "brake", 1], ["Throttle", "throttle", 0]] as const
    : kind === "handbrake" ? [["Handbrake", "", 0]] as const : []);

  const get = (key: string) => found?.settings.find((setting) => setting.key === key && setting.value !== null);
  /** The key as the device names it: throttleMin on pedals, min on the handbrake. */
  const named = (prefix: string, name: string) => prefix ? prefix + name : name[0].toLowerCase() + name.slice(1);
  const curveOf = (prefix: string) => [1, 2, 3, 4, 5].map((n) => get(named(prefix, `Y${n}`))?.value);
  const fill = (value: number) => `${value}%`;

  async function read() {
    if (!device) return;
    busy = true; error = "";
    try {
      found = await invoke<Found>("read_device_settings", { id: device.id });
      await defaultSensorMix(device.name);
    }
    catch (reason) { error = String(reason); }
    finally { busy = false; }
  }

  // A pedal set starts at an even mix of angle and load cell. Set once, so a
  // later choice is left alone.
  async function defaultSensorMix(name: string) {
    const share = get("brakeSensor");
    const done = `sensorMixSet:${name}`;
    if (kind !== "pedals" || !share || localStorage.getItem(done)) return;
    if (share.value !== 50) {
      if (!await write("brakeSensor", 50)) return;
      message = "Brake sensor mix set to 50/50, the starting point. Change it under Brake.";
    }
    localStorage.setItem(done, "yes");
  }

  async function find() {
    if (busy || calibrating) return;
    try {
      const devices = await invoke<Device[]>("list_devices");
      const next = devices.find((item) => item.kind === kind && item.manufacturer === "MOZA" && item.connected) ?? null;
      looked = true;
      if (next?.id === device?.id) {
        if (stale && next) { stale = false; await read(); }
        return;
      }
      stale = false;
      device = next; found = null; error = ""; message = ""; peak = 0; history = [];
      await read();
    } catch (reason) { error = String(reason); }
  }

  async function write(key: string, value: number) {
    const setting = get(key);
    if (!device || !setting) return false;
    if (setting.warning && !window.confirm(setting.warning)) return false;
    try {
      setting.value = await invoke<number>("write_device_setting", { id: device.id, key, value });
      return true;
    } catch (reason) { error = String(reason); return false; }
  }

  async function change(entries: [string, number][]) {
    busy = true; error = ""; message = "";
    let saved = true;
    for (const [key, value] of entries) {
      if (get(key)?.value === value) continue;
      if (!(await write(key, value))) { saved = false; break; }
    }
    busy = false;
    if (saved) message = "Saved on the device.";
    else await read();
  }

  async function calibrate(name: string, start: boolean, how = "") {
    if (!device || (start && !window.confirm(`Calibrate the ${name.toLowerCase()}? ${how} This replaces its saved calibration.`))) return;
    busy = true; error = ""; message = "";
    try {
      await invoke("calibrate_device", { id: device.id, name, start });
      calibrating = start ? name : "";
      if (!start) { message = `${name} calibration saved.`; await read(); }
    } catch (reason) { error = String(reason); }
    finally { busy = false; }
  }

  function sample() {
    const now = performance.now();
    // Whole percents: sensor noise alone should not redraw the graph.
    const values = live.map((value) => value === null || value === undefined ? null : Math.round(value));
    if (kind === "handbrake") peak = Math.max(peak, values[0] ?? 0);
    const same = (entry: { values: (number | null)[] }) => values.every((value, index) => entry.values[index] === value);
    const last = history.at(-1);
    // A flat line that already fills the graph looks the same however often it is drawn.
    if (last && now - history[0].at >= HISTORY_MS - 200 && history.every(same)) return;
    // Coming back from such a rest, the flat stretch is filled in first.
    const before = last && now - last.at > 200
      ? [{ at: now - HISTORY_MS, values: last.values }, { at: now - 50, values: last.values }]
      : history.filter((entry) => now - entry.at <= HISTORY_MS);
    history = [...before, { at: now, values }];
  }

  function trace(index: number) {
    const now = history.at(-1)?.at ?? 0;
    let path = "";
    let drawing = false;
    for (const entry of history) {
      const value = entry.values[index];
      if (value === null || value === undefined) { drawing = false; continue; }
      path += `${drawing ? "L" : "M"}${(600 - (now - entry.at) / HISTORY_MS * 600).toFixed(1)},${(100 - value).toFixed(1)}`;
      drawing = true;
    }
    return path;
  }

  onMount(() => {
    void find();
    const timer = window.setInterval(find, 2000);
    const stop = kind === "shifter" ? undefined : repeat(sample, 50);
    return () => { window.clearInterval(timer); stop?.(); };
  });
</script>

{#snippet graph(names: string[], colours: string[])}
  <figure>
    <svg viewBox="0 0 600 100" preserveAspectRatio="none" role="img" aria-label="Input over the last five seconds">
      <path class="guide" d="M0,50H600" />
      {#each colours as colour, index}<path d={trace(index)} style="stroke:{colour}" />{/each}
    </svg>
    <figcaption>
      {#each [...names.entries()].reverse() as [index, name]}
        <span><i style="background:{colours[index]}"></i>{name} <b>{live[index] === null || live[index] === undefined ? "—" : `${Math.round(live[index]!)}%`}</b></span>
      {/each}
      <span class="span">Last 5 seconds</span>
    </figcaption>
  </figure>
{/snippet}

{#snippet gate()}
  <section class="card gatecard">
    <svg class="gate" viewBox="0 0 200 130" role="img" aria-label={gear === null ? "Neutral" : `Gear ${GATE[gear]?.[0]}`}>
      <path d="M20,30V65H180V30M60,30V100M100,30V100M140,30V100" />
      {#each GATE as [name, x, y], index (name)}
        <text {x} y={y < 60 ? 14 : 124} class:on={gear === index}>{name}</text>
      {/each}
      <circle cx="0" cy="0" r="12" style:transform="translate({gear === null ? 100 : GATE[gear][1]}px, {gear === null ? 65 : GATE[gear][2] < 60 ? 30 : 100}px)" />
    </svg>
    <strong class="letter" aria-hidden="true">{gear === null ? "N" : GATE[gear][0]}</strong>
  </section>
{/snippet}

<div class="panel {kind}">
{#if !device}
  <div class="card empty">
    {#if !looked}<Spinner label="Looking for the device…" />{:else}<Spinner size={28} label={`No MOZA ${kind} connected. Waiting for it to be plugged in…`} />{/if}
  </div>
  {#if kind === "shifter"}<div class="side">{@render extra?.()}{@render gate()}</div>{/if}
{:else}
  <section class="card top">
    <div class="art"><DeviceArt {kind} name={device.name} /></div>
    <div class="about">
      <span class="pill live">Connected</span>
      <h2>{device.name}</h2>
      <p>Manufacturer: Moza Racing</p>
      <button type="button" onclick={read} disabled={busy || !!calibrating}>Read again</button>
    </div>
    {#if kind === "pedals"}{@render graph(["Throttle", "Brake", "Clutch"], COLOURS)}{/if}
    {#if kind === "handbrake"}
      <div class="meter">
        <strong>{live[0] === null || live[0] === undefined ? "—" : Math.round(live[0])}<small>%</small></strong>
        <span>Hardest pull {peak}%</span>
        <button type="button" onclick={() => (peak = 0)}>Reset</button>
      </div>
    {/if}
  </section>

  {#if error}<p class="error wide" role="alert">{privacy.text(error)}</p>{/if}
  {#if message}<p class="saved wide" role="status">{message}</p>{/if}
  {#if !found && busy}<Spinner label="Asking the device…" />{/if}

  {#if kind === "shifter"}
    <div class="side">
      {@render extra?.()}
      {#if found}
        {@const direction = get("direction")}
        {#if direction || found.calibrations.length}
          <section class="card rows">
            {#if direction}
              <label class="toggle"><span>Reverse shift direction</span>
                <input type="checkbox" checked={direction.value === 1} disabled={busy}
                  onchange={(event) => change([["direction", event.currentTarget.checked ? 1 : 0]])} /></label>
            {/if}
            {#each found.calibrations as [name, how] (name)}
              {#if calibrating === name}
                <div class="running"><span>{how}</span><button class="primary" type="button" disabled={busy} onclick={() => calibrate(name, false)}>Done</button></div>
              {:else}
                <div class="toggle"><span>Calibrate</span><button type="button" disabled={busy || !!calibrating} onclick={() => calibrate(name, true, how)}>Start calibration</button></div>
              {/if}
            {/each}
          </section>
        {/if}
      {/if}
      {@render gate()}
    </div>
    <!-- A sequential shifter's lights and paddle mode. Nothing shows for the H-pattern. -->
    {#if found}
      {#key device.id}<div class="wide"><DeviceSettings id={device.id} auto only={/^(paddleSync|light)/} /></div>{/key}
    {/if}
  {/if}

  {#if found}
    {#if kind !== "shifter"}
    <div class="columns">
      {#each sections as [title, prefix, index] (title)}
        {@const curve = curveOf(prefix)}
        {@const direction = get(named(prefix, "Direction"))}
        {@const mode = get("mode")}
        {@const threshold = get("threshold")}
        {@const share = prefix === "brake" ? get("brakeSensor") : undefined}
        {@const position = live[index] === null || live[index] === undefined ? null : Math.round(live[index]!)}
        <section class="card">
          <div class="head"><h3>{title}</h3><b>{position === null ? "—" : `${position.toFixed(0)}%`}</b></div>
          <div class="bar">
            <i style:transform="scaleX({(position ?? 0) / 100})"></i>
            {#if prefix === "" && mode?.value === 1 && threshold}<u style="left:{threshold.value}%"></u>{/if}
          </div>

          {#if kind === "handbrake"}{@render graph([title], ["var(--kmd-accent)"])}{/if}

          <div class="body">
          {#if curve.every((value) => value !== undefined && value !== null)}
            <div class="curve">
              <h4>Response curve</h4>
              <DeviceCurve label={title} values={curve as number[]} live={position} disabled={busy || !!calibrating}
                storageKey={`curveShape:${device.name}:${title}`}
                min={get(named(prefix, "Min"))?.value ?? 0} max={get(named(prefix, "Max"))?.value ?? 100}
                onCommit={(ys, [from, to]) => change([
                  [named(prefix, "Min"), from], [named(prefix, "Max"), to],
                  ...ys.map((y, at): [string, number] => [named(prefix, `Y${at + 1}`), y]),
                ])} />
            </div>
          {/if}
          <div class="options">
          <h4>Settings</h4>
          {#if prefix === "" && mode}
            <div class="segment" role="group" aria-label="Handbrake mode">
              {#each ["Axis", "Button"] as name, value}
                <button type="button" disabled={busy} aria-pressed={mode.value === value} onclick={() => change([["mode", value]])}>{name}</button>
              {/each}
            </div>
          {/if}

          {#each [["threshold", "Button trigger point"], [named(prefix, "Min"), "Range start"], [named(prefix, "Max"), "Range end"]] as [key, label] (key)}
            {@const setting = get(key)}
            {#if setting && (key !== "threshold" || mode?.value === 1)}
              <label class="slider"><span>{label}<output>{setting.value}%</output></span>
                <input type="range" min="0" max="100" value={setting.value} disabled={busy} style="--fill:{fill(setting.value!)}"
                  oninput={(event) => event.currentTarget.style.setProperty("--fill", fill(Number(event.currentTarget.value)))}
                  onchange={(event) => change([[key, Number(event.currentTarget.value)]])} /></label>
            {/if}
          {/each}

          {#if share}
            <label class="slider"><span>Sensor mix<output>{100 - share.value!}% angle · {share.value}% load cell</output></span>
              <input type="range" min="0" max="100" value={share.value} disabled={busy} style="--fill:{fill(share.value!)}"
                oninput={(event) => event.currentTarget.style.setProperty("--fill", fill(Number(event.currentTarget.value)))}
                onchange={(event) => change([["brakeSensor", Number(event.currentTarget.value)]])} /></label>
          {/if}

          {#if direction}
            <label class="toggle"><span>Reverse</span>
              <input type="checkbox" checked={direction.value === 1} disabled={busy}
                onchange={(event) => change([[named(prefix, "Direction"), event.currentTarget.checked ? 1 : 0]])} /></label>
          {/if}

          {#each found.calibrations.filter(([name]) => name === title) as [name, how] (name)}
            {#if calibrating === name}
              <div class="running"><span>{how}</span><button class="primary" type="button" disabled={busy} onclick={() => calibrate(name, false)}>Done</button></div>
            {:else}
              <button type="button" disabled={busy || !!calibrating} onclick={() => calibrate(name, true, how)}>Calibrate</button>
            {/if}
          {/each}
          </div>
          </div>
        </section>
      {/each}

    </div>
    {/if}
    <p class="wide">Stored on the hardware, so every game gets it. A change is written as soon as you make it, then read back.</p>
  {/if}
{/if}
</div>

<style>
  .panel { display: grid; gap: 14px; }
  .panel :global(.card) { margin: 0; }
  p, figcaption { color: var(--kmd-muted); font-size: 12.5px; }
  .empty { padding: 40px; text-align: center; }
  .top { display: flex; align-items: center; flex-wrap: wrap; gap: 24px; }
  .art { width: 220px; height: 160px; }
  .about { display: grid; justify-items: start; gap: 4px; }
  figure { flex: 1; min-width: 280px; }
  figure svg { display: block; width: 100%; height: 130px; background: var(--kmd-canvas); border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); }
  figure path { fill: none; stroke-width: 2; vector-effect: non-scaling-stroke; }
  figure .guide { stroke: var(--kmd-stroke-hover); stroke-width: 1; stroke-dasharray: 4 4; }
  figcaption { display: flex; gap: 18px; margin-top: 6px; }
  figcaption span { display: flex; align-items: center; gap: 6px; }
  figcaption i { width: 10px; height: 3px; border-radius: 2px; }
  figcaption b { color: var(--kmd-text); min-width: 3em; font-variant-numeric: tabular-nums; }
  .side { display: grid; gap: 14px; align-content: start; min-width: 0; }
  .rows { display: grid; gap: 14px; }
  .gatecard { display: flex; align-items: center; justify-content: space-around; flex-wrap: wrap; gap: 24px; padding-block: 36px; }
  .gate { width: 100%; max-width: 320px; overflow: visible; }
  .gate path { fill: none; stroke: var(--kmd-stroke-hover); stroke-width: 16; stroke-linecap: round; stroke-linejoin: round; }
  .gate text { fill: var(--kmd-muted); font-size: 13px; font-weight: 700; text-anchor: middle; }
  .gate text.on { fill: var(--kmd-accent); }
  .gate circle { fill: var(--kmd-accent); filter: drop-shadow(0 0 7px var(--kmd-glow)); transition: transform 0.14s ease-out; }
  .letter { min-width: 1.2em; font-family: var(--font-numeric); font-size: 108px; font-style: italic; line-height: 1; text-align: center; color: var(--kmd-accent); text-shadow: 0 0 24px color-mix(in srgb, var(--kmd-glow) 55%, transparent); }
  .columns { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr)); gap: 14px; align-items: start; }
  .columns .card { display: grid; gap: 12px; container-type: inline-size; }
  .body, .options { display: grid; gap: 12px; align-content: start; min-width: 0; }
  .curve { display: grid; gap: 8px; align-content: start; min-width: 0; }
  h4 { margin: 0; font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--kmd-muted); }
  .columns figure { min-width: 0; }
  .columns figure svg { height: 90px; }
  figcaption .span { margin-left: auto; }
  .meter { display: grid; justify-items: center; gap: 4px; font-size: 12.5px; color: var(--kmd-muted); }
  .meter strong { font-size: 52px; line-height: 1; color: var(--kmd-text); font-family: var(--font-numeric); }
  .meter small { font-size: 20px; color: var(--kmd-muted); }
  .meter button { padding: 3px 12px; font-size: 11.5px; }
  @container (min-width: 620px) { .body { grid-template-columns: 1fr 1fr; gap: 28px; } }
  /* One lever: its picture stands beside the settings. */
  @media (min-width: 1100px) {
    .handbrake, .shifter { grid-template-columns: minmax(300px, 2fr) 3fr; align-items: start; }
    .handbrake :global(.wide), .shifter :global(.wide) { grid-column: 1 / -1; }
    /* A message between the two cards would push the second one underneath. */
    .handbrake .saved, .handbrake .error, .shifter .saved, .shifter .error { order: -1; }
    .handbrake .top, .shifter .top { flex-direction: column; text-align: center; grid-row: span 1; }
    .handbrake .about, .shifter .about { justify-items: center; }
    .shifter .art { width: 100%; height: 340px; }
    .handbrake .art { width: 100%; height: 300px; }
  }
  .head, .toggle, .slider span { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .head b, output { font-family: var(--font-numeric); }
  .bar { position: relative; height: 10px; border-radius: 5px; background: var(--kmd-canvas); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--kmd-accent); transform-origin: left; }
  .bar u { position: absolute; inset-block: 0; border-left: 2px solid var(--kmd-warning); }
  .slider { display: grid; gap: 6px; font-size: 13px; }
  .toggle { font-size: 13px; }
  .segment { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .segment button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .running { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border: 1px solid var(--kmd-accent); border-radius: 8px; font-size: 12.5px; }
  .error { color: var(--kmd-warning); }
  .saved { color: var(--kmd-live); }
</style>
