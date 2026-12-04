<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Axis = { id: string; device: string; name: string; raw: number; min: number; max: number };

  type Snapshot = {
    telemetry: {
      active_game: string | null; connected: boolean; feed_state: string; rpm: number | null; max_rpm: number | null;
      speed_kmh: number | null; gear: number | null; left: boolean; right: boolean;
      selectors: (boolean | null)[]; truck_lights: number | null; truck_wipers: boolean | null; note: string;
    };
    devices: { id: string; name: string; port: string | null }[];
    running_games: string[];
    active_presets: Record<string, string>;
    wheelbase: { state: string; message: string };
    wheel_rgb: string;
    ambient_rgb: string;
    mapping_status: string;
    virtual_status: string;
    input_timing: { direct_input_ms: number | null; direct_input_device: string | null; vjoy_ms: number | null };
    mapped_keyboard: boolean;
    last_press: { sequence: number; label: string; button: number } | null;
    axes: Axis[];
    stalks: string;
  };

  let snapshot = $state<Snapshot | null>(null);
  let paused = $state(false);
  let pending = false;
  let error = $state("");
  let exportMessage = $state("");
  let exporting = $state(false);
  let updated = $state("");
  let activity = $state<{ id: number; time: string; detail: string }[]>([]);
  let sequence = 0;
  let previous = new Map<string, string>();

  const presetLabels: Record<string, string> = {
    wheelbase: "Wheelbase", steering_wheel: "Steering wheel", pedals: "Pedals", lighting: "Ambient RGB",
    meter: "Dash", farming_control_panel: "Farming Control Panel", vibration_module: "Vibration Module",
  };

  function record(snapshot: Snapshot, time: string) {
    const statuses = new Map([
      ["Telemetry", snapshot.telemetry.note],
      ["Running games", snapshot.running_games.join(", ") || "None detected"],
      ...Object.entries(presetLabels).map(([category, label]): [string, string] =>
        [`${label} preset`, snapshot.active_presets[category] ?? "None"]),
      ["Wheelbase", snapshot.wheelbase.message || snapshot.wheelbase.state],
      ["Wheel RGB", snapshot.wheel_rgb.replace(/ · \d+ RPM$/, " · receiving RPM")],
      ["Ambient RGB", snapshot.ambient_rgb.replace(/ · \d+ RPM$/, " · receiving RPM")],
      ["Hardware", snapshot.devices.map((device) => device.name).sort().join(", ") || "No serial devices"],
      ["Mapping", snapshot.mapping_status],
      ["vJoy", snapshot.virtual_status],
      ["Slow DirectInput read", snapshot.input_timing.direct_input_ms
        ? `${snapshot.input_timing.direct_input_device} � ${snapshot.input_timing.direct_input_ms} ms` : ""],
      ["Slow vJoy update", snapshot.input_timing.vjoy_ms ? `${snapshot.input_timing.vjoy_ms} ms` : ""],
      ["Keyboard output", snapshot.mapped_keyboard ? "Enabled" : "Disabled"],
      ["Indicator stalks", snapshot.stalks],
      ["Button input", snapshot.last_press ? `${snapshot.last_press.label} · Button ${snapshot.last_press.button}` : ""],
    ]);
    const entries = [...statuses].filter(([key, value]) => value && (previous.get(key) !== value ||
      (key === "Button input" && snapshot.last_press?.sequence !== lastPress)));
    lastPress = snapshot.last_press?.sequence;
    if (entries.length) activity = [...entries.map(([key, value]) => ({ id: ++sequence, time, detail: `${key} · ${value}` })), ...activity].slice(0, 100);
    previous = statuses;
  }

  let lastPress: number | undefined;
  let axisId = $state("");
  let selectedAxis = $derived(snapshot?.axes.find((axis) => axis.id === axisId));
  let released = $state<number | null>(null);
  let pressed = $state<number | null>(null);
  let deadzone = $state(0);
  let curve = $state(1);
  let invert = $state(false);
  let smoothingMs = $state(0);
  let smoothed = $state<number | null>(null);
  let lastAxisSample: number | null = null;

  function updatePedalPreview(current: Snapshot) {
    const axis = current.axes.find((axis) => axis.id === axisId);
    const target = axis ? calibratedValue(axis) : null;
    const now = performance.now();
    if (target === null || smoothed === null || lastAxisSample === null || smoothingMs === 0) {
      smoothed = target;
    } else {
      const weight = 1 - Math.exp(-(now - lastAxisSample) / smoothingMs);
      smoothed += (target - smoothed) * weight;
    }
    lastAxisSample = target === null ? null : now;
  }

  function selectAxis(value: string) {
    axisId = value;
    released = null;
    pressed = null;
    deadzone = 0;
    curve = 1;
    invert = false;
    smoothingMs = 0;
    smoothed = null;
    lastAxisSample = null;
  }

  function calibratedValue(axis: Axis) {
    const start = released ?? axis.min;
    const end = pressed ?? axis.max;
    if (start === end || (axis.min >= axis.max && (released === null || pressed === null))) return null;
    const normalized = Math.max(0, Math.min(1, (axis.raw - start) / (end - start)));
    const position = invert ? 1 - normalized : normalized;
    const neutral = deadzone / 100;
    return Math.pow(Math.max(0, (position - neutral) / (1 - neutral)), curve) * 100;
  }


  async function refresh() {
    if (paused || pending) return;
    pending = true;
    try {
      const current = await invoke<Snapshot>("get_diagnostics");
      if (paused) return;
      updated = new Date().toLocaleTimeString();
      record(current, updated);
      snapshot = current;
      updatePedalPreview(current);
      error = "";
    } catch (reason) {
      error = String(reason);
    } finally {
      pending = false;
    }
  }

  async function exportDiagnostics() {
    if (exporting) return;
    exporting = true;
    exportMessage = "";
    try {
      const name = await invoke<string>("export_diagnostics");
      exportMessage = `Saved ${name} in Documents / KimDog Controller / Diagnostics.`;
    } catch (reason) {
      exportMessage = String(reason);
    } finally {
      exporting = false;
    }
  }

  onMount(() => {
    void refresh();
    const timer = window.setInterval(refresh, 100);
    return () => window.clearInterval(timer);
  });
</script>

<div class="page">
  <header>
    <div><h1>Debug Console</h1><p>{paused ? "Paused" : updated ? `Live · last update ${updated}` : "Waiting for a snapshot"}</p></div>
    <div class="actions">
      <button onclick={() => { paused = !paused; if (!paused) void refresh(); }}>{paused ? "Resume" : "Pause"}</button>
      <button onclick={exportDiagnostics} disabled={exporting}>{exporting ? "Exporting…" : "Export diagnostics"}</button>
      <button onclick={() => activity = []} disabled={!activity.length}>Clear activity</button>
    </div>
  </header>
  {#if exportMessage}<p role="status">{privacy.text(exportMessage)}</p>{/if}
  {#if error}<p role="alert" class="error">{privacy.text(error)}</p>{/if}
  {#if snapshot}
    {@const tele = snapshot.telemetry}
    <div class="grid">
      <section>
        <h2>Game telemetry</h2>
        <p>{tele.active_game ?? "No active game"} · {tele.connected ? "Live feed" : tele.feed_state}</p>
        <p>{tele.note}</p>
        <dl>
          <dt>RPM / max RPM</dt><dd>{tele.rpm ?? "—"} / {tele.max_rpm ?? "—"}</dd>
          <dt>Speed</dt><dd>{tele.speed_kmh == null ? "—" : tele.speed_kmh.toFixed(1) + " km/h"}</dd>
          <dt>Gear</dt><dd>{tele.gear ?? "—"}</dd>
          <dt>Indicators</dt><dd>{tele.connected ? `${tele.left ? "Left on" : "Left off"} · ${tele.right ? "Right on" : "Right off"}` : "—"}</dd>
          <dt>Selectors</dt><dd>{tele.selectors.map((value) => value == null ? "—" : value ? "On" : "Off").join(" / ")}</dd>
          <dt>Truck lights / wipers</dt><dd>{tele.truck_lights ?? "—"} / {tele.truck_wipers == null ? "—" : tele.truck_wipers ? "On" : "Off"}</dd>
        </dl>
        {#if tele.rpm != null && tele.max_rpm != null && tele.max_rpm > 0}
          <meter aria-label="Engine RPM" min="0" max={tele.max_rpm} value={tele.rpm}></meter>
        {/if}
      </section>
      <section>
        <h2>Hardware and output</h2>
        <dl>
          <dt>Serial devices</dt><dd>{snapshot.devices.map((device) => device.port && !device.name.includes(device.port) ? `${device.name} (${device.port})` : device.name).join(", ") || "None detected"}</dd>
          <dt>Running games</dt><dd>{snapshot.running_games.join(", ") || "None detected"}</dd>
          {#each Object.entries(snapshot.active_presets) as [category, preset] (category)}
            <dt>{presetLabels[category]} preset</dt><dd>{preset}</dd>
          {/each}
          <dt>Wheelbase</dt><dd>{privacy.text(snapshot.wheelbase.message) || "Waiting for a wheelbase"}</dd>
          <dt>Wheel RGB</dt><dd>{snapshot.wheel_rgb}</dd>
          <dt>Ambient RGB</dt><dd>{snapshot.ambient_rgb}</dd>
          <dt>Input mapping</dt><dd>{snapshot.mapping_status} · keyboard {snapshot.mapped_keyboard ? "enabled" : "disabled"}</dd>
          <dt>vJoy</dt><dd>{snapshot.virtual_status}</dd>
          {#if snapshot.input_timing.direct_input_ms}
            <dt>Last slow DirectInput read</dt><dd>{snapshot.input_timing.direct_input_device} � {snapshot.input_timing.direct_input_ms} ms</dd>
          {/if}
          {#if snapshot.input_timing.vjoy_ms}
            <dt>Last slow vJoy update</dt><dd>{snapshot.input_timing.vjoy_ms} ms</dd>
          {/if}
          <dt>Indicator stalks</dt><dd>{snapshot.stalks}</dd>
        </dl>
      </section>
    </div>
    <section>
      <h2>Controller input</h2>
      <p>Last button: {snapshot.last_press ? `${snapshot.last_press.label} · Button ${snapshot.last_press.button}` : "—"}</p>
      {#each snapshot.axes as axis (axis.id)}
        <div class="axis">
          <span>{axis.device} · {axis.name}</span><span>{axis.raw} {axis.max > axis.min ? `(${axis.min} to ${axis.max})` : "· driver range unavailable"}</span>
          {#if axis.max > axis.min}<meter aria-label={axis.name} min={axis.min} max={axis.max} value={axis.raw}></meter>{/if}
        </div>
      {:else}
        <p>No live axes reported. Connect a DirectInput controller or pedal set to inspect raw values on Windows.</p>
      {/each}
      {#if snapshot.axes.length}
        <div class="calibration">
          <h3>Pedal calibration preview</h3>
          <label>Axis
            <select value={axisId} onchange={(event) => selectAxis(event.currentTarget.value)}>
              <option value="">Choose an axis</option>
              {#each snapshot.axes as axis (axis.id)}
                <option value={axis.id}>{axis.device} · {axis.name}</option>
              {/each}
            </select>
          </label>
          {#if selectedAxis}
            {@const axis = selectedAxis}
            {@const value = smoothingMs === 0 ? calibratedValue(axis) : smoothed}
            <div class="actions">
              <button disabled={paused} onclick={() => released = axis.raw}>Capture released {released ?? ""}</button>
              <button disabled={paused} onclick={() => pressed = axis.raw}>Capture fully pressed {pressed ?? ""}</button>
            </div>
            {#if paused}<p>Resume live updates to capture pedal positions.</p>{/if}
            <label>Deadzone <input type="range" min="0" max="30" bind:value={deadzone} /> {deadzone}%</label>
            <label>Response curve <input type="range" min="0.5" max="3" step="0.1" bind:value={curve} /> {curve.toFixed(1)}</label>
            <label>Smoothing <input type="range" min="0" max="500" step="25" bind:value={smoothingMs} /> {smoothingMs === 0 ? "Off" : `${smoothingMs} ms`}</label>
            <label><input type="checkbox" bind:checked={invert} /> Invert calibrated reading</label>
            {#if value !== null}
              <span>Calibrated reading {value.toFixed(1)}%</span>
              <meter aria-label="Calibrated pedal reading" min="0" max="100" {value}></meter>
            {:else}
              <p>Capture two distinct positions to preview calibration.</p>
            {/if}
            <p>Preview only. Your game continues to receive the device's normal input.</p>
          {/if}
        </div>
      {/if}
    </section>
    <section>
      <h2>Recent activity</h2>
      <ol>
        {#each activity as entry (entry.id)}
          <li><time>{entry.time}</time><span>{privacy.text(entry.detail)}</span></li>
        {:else}<li>Waiting for the next status change.</li>{/each}
      </ol>
    </section>
  {/if}
</div>

<style>
  .page { padding: 28px 32px 48px; max-width: 1200px; display: grid; gap: 14px; }
  header,.actions { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px; }
  h1 { font-size: 24px; }
  h2 { font-size: 17px; margin-bottom: 8px; }
  p,dt,time { color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
  .grid { display: grid; grid-template-columns: repeat(auto-fit,minmax(min(320px,100%),1fr)); gap: 14px; }
  section { background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); padding: 16px; }
  dl { display: grid; grid-template-columns: minmax(95px,auto) 1fr; gap: 5px 12px; margin: 10px 0; }
  dd { margin: 0; }
  meter { width: 100%; height: 15px; display: block; }
  ol { max-height: 280px; overflow: auto; list-style: none; padding: 0; margin: 0; }
  li,.axis { display: grid; grid-template-columns: auto 1fr; gap: 4px 12px; padding: 4px 0; }
  .axis meter { grid-column: 1 / -1; }
  .axis span:nth-child(2) { justify-self: end; }
  button { background: var(--kmd-raised); border: 1px solid var(--kmd-stroke); border-radius: 8px; padding: 8px 12px; }
  button:disabled { opacity: .5; }
  .calibration { border-top: 1px solid var(--kmd-stroke); margin-top: 14px; padding-top: 14px; display: grid; gap: 8px; }
  .calibration label { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .calibration .actions { justify-content: flex-start; }
  .calibration select { max-width: 100%; }
</style>
