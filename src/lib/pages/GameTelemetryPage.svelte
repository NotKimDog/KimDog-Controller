<script lang="ts">
  import { GAME_ART as cdn } from "../cdn";
  import { every } from "../ui.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-shell";
  import { onMount } from "svelte";
  import { images } from "../artwork";
  import { convertTelemetryReading, loadTelemetryUnits, saveTelemetryUnits, usesMiles } from "../telemetry-units";
  import { privacy } from "../privacy.svelte";

  type Channel = { id: string; label: string; unit: string; value: number };
  type ChannelGroup = { title: string; rows: Reading[] };
  type Reading = [label: string, value: number | null, unit?: string, decimals?: number];
  type Live = {
    schema_version: number; has_more_telemetry: boolean; source_sequence: string | null; native_channels: Channel[];
    active_game: string | null; connected: boolean; feed_state: string; note: string;
    rpm: number | null; max_rpm: number | null; speed_kmh: number | null; gear: number | null;
    turns: [boolean, boolean] | null; selectors: [boolean | null, boolean | null];
    inputs: Record<"throttle" | "brake" | "clutch" | "steering", number | null>;
    extra: Record<string, number>; metadata: Record<string, string>;
    left: boolean; right: boolean;
    truck_lights: number | null; truck_wipers: boolean | null;
  };

  let { onGames }: { onGames: () => void } = $props();
  let live = $state<Live>();
  let preset = $state("—");
  let error = $state("");
  let reading = false;
  let search = $state("");
  let showMore = $state(false);
  let units = $state(loadTelemetryUnits());
  const imperial = $derived(usesMiles(units, live?.active_game));
  let exportStatus = $state("");
  let dashboardStatus = $state("");
  const formatters = new Map<number, Intl.NumberFormat>();
  const native = $derived((live?.native_channels ?? []).filter(({ id, label, unit }) =>
    `${id} ${label} ${unit}`.toLowerCase().includes(search.trim().toLowerCase())));
  function format(value: number | null, decimals = 2) {
    if (value == null || !Number.isFinite(value)) return "—";
    if (!formatters.has(decimals)) {
      formatters.set(decimals, new Intl.NumberFormat(undefined, { maximumFractionDigits: decimals }));
    }
    return formatters.get(decimals)!.format(Math.abs(value) < 0.5 * 10 ** -decimals ? 0 : value);
  }

  function asPercent(value: number | null) {
    return value == null ? null : value * 100;
  }

  function formatDuration(seconds: number) {
    if (seconds < 60) return format(Math.floor(seconds * 100) / 100) + " s";
    const total = Math.floor(seconds);
    const remainder = String(total % 60).padStart(2, "0");
    if (total < 3600) return `${Math.floor(total / 60)}:${remainder}`;
    return `${Math.floor(total / 3600)}:${String(Math.floor(total / 60) % 60).padStart(2, "0")}:${remainder}`;
  }

  function gameGroups(extra: Record<string, number>, includeDetails: boolean): { timing?: ChannelGroup; details: ChannelGroup[] } {
    const timing: ChannelGroup = {
      title: "Route time (s)" in extra || "Route distance (m)" in extra ? "Route and Navigation"
        : Object.keys(extra).some((label) => /\bstage\b/i.test(label)) ? "Timing and Stage"
        : "Session Timing",
      rows: [],
    };
    const setup: ChannelGroup = { title: "Vehicle State", rows: [] };
    const temperatures: ChannelGroup = { title: "Tyre and Brake Temperatures", rows: [] };
    const tires: ChannelGroup = { title: "Wheel Speed, Load and Pressure", rows: [] };
    const forces: ChannelGroup = { title: "Tyre Forces and Slip", rows: [] };
    const suspension: ChannelGroup = { title: "Suspension", rows: [] };
    const motion: ChannelGroup = { title: "Position and Motion", rows: [] };
    const other: ChannelGroup = { title: "Other Game Channels", rows: [] };
    const timingOrder = ["Stage time", "Session time", "Last stage time", "First sector time", "Second sector time", "Sector index", "Stage distance", "Stage length", "Current lap time", "Last lap time", "Best lap time", "Last sector time", "Session time remaining", "Laps completed", "Race position", "Route time", "Route distance"];

    for (const [key, value] of Object.entries(extra)) {
      const match = /^(.*) \(([^()]*)\)$/.exec(key);
      const label = match?.[1] ?? key;
      const unit = match?.[2];
      if (!includeDetails && !timingOrder.includes(label)) continue;
      const group = timingOrder.includes(label) ? timing
        : /fuel|brake bias|force feedback|idle speed|forward gears/i.test(label) ? setup
        : /temperature/i.test(label) ? temperatures
        : /suspension/i.test(label) ? suspension
        : /slip|tyre .*force|aligning moment/i.test(label) ? forces
        : /wheel |tyre /i.test(label) ? tires
        : /position|velocity|acceleration|heading|pitch|roll/i.test(label) ? motion
        : other;
      group.rows.push([label, value, unit, unit === "RPM" ? 0 : undefined]);
    }
    timing.rows.sort(([left], [right]) => timingOrder.indexOf(left) - timingOrder.indexOf(right));
    return {
      timing: timing.rows.length ? timing : undefined,
      details: [setup, tires, temperatures, suspension, motion, forces, other].filter((group) => group.rows.length),
    };
  }

  async function copySnapshot() {
    if (!live?.connected) return;
    try {
      const full = await invoke<Live>("get_live_game_telemetry", { includeNative: true, includeDetails: true });
      await navigator.clipboard.writeText(JSON.stringify({ ...full, captured_at: new Date().toISOString() }, null, 2));
      exportStatus = "Snapshot copied";
    } catch {
      exportStatus = "Clipboard unavailable";
    }
  }

  async function copyDashboardUrl() {
    try {
      await navigator.clipboard.writeText("http://localhost:8765/");
      dashboardStatus = "Dashboard URL copied";
    } catch {
      dashboardStatus = "Open http://localhost:8765 in a browser";
    }
  }

  async function openDashboard() {
    try {
      await open("http://localhost:8765/");
    } catch {
      await copyDashboardUrl();
    }
  }

  const cover = $derived(live?.active_game ? images[live.active_game] : undefined);
  const status = $derived(live?.connected ? "Live" : ({
    unavailable: "Unavailable", waiting: "Waiting for feed", weak: "Last sample · waiting for feed", lost: "Last values · feed stopped",
  } as Record<string, string>)[live?.feed_state ?? ""] ?? "Standby");

  function refreshPreset() {
    void invoke<string>("get_active_game_preset").then((value) => preset = value).catch(() => preset = "—");
  }

  async function refresh() {
    if (reading || document.hidden) return;
    reading = true;
    try {
      const next = await invoke<Live>("get_live_game_telemetry", { includeNative: showMore, includeDetails: showMore });
      if (next.active_game !== live?.active_game) {
        showMore = false;
        search = "";
        refreshPreset();
      }
      live = next;
      error = "";
    } catch (reason) {
      error = String(reason);
    } finally {
      reading = false;
    }
  }

  onMount(() => {
    void refresh();
    refreshPreset();
    const feed = every(50, refresh);
    const profiles = every(1500, refreshPreset);
    return () => { feed(); profiles(); };
  });

</script>

{#snippet readingValue(label: string, value: number | null, unit?: string, decimals?: number)}
  {@const reading = convertTelemetryReading(label, value, unit, imperial)}
  {#if value != null && Number.isFinite(value) && value >= 0 && unit === "s" && /time|duration/i.test(label)}
    {formatDuration(value)}
  {:else}
    {format(reading.value, reading.unit === "mph" || reading.unit === "km/h" ? 0 : reading.unit === "t" ? 2 : decimals)}{#if reading.unit && value != null}<small class:percent={reading.unit === "%"}>{reading.unit}</small>{/if}
  {/if}
{/snippet}

{#snippet readings(rows: Reading[])}
  <dl class="readings">
    {#each rows as [label, value, unit, decimals] (label)}
      <div class="reading">
        <dt title={label.replace(/ \(kg\)$/i, "")}>{label.replace(/ \(kg\)$/i, "")}</dt>
        <dd>{@render readingValue(label, value, unit, decimals)}</dd>
      </div>
    {/each}
  </dl>
{/snippet}

<section class="telemetry">
  <header class="page-header">
    <h1>Game Telemetry</h1>
    <div class="export">
      <button onclick={openDashboard}>Open Web Dashboard</button>
      {#if dashboardStatus}<span role="status">{dashboardStatus}</span>{/if}
      <label class="units">Units
        <select bind:value={units} onchange={(event) => saveTelemetryUnits(event.currentTarget.value as typeof units)}>
          <option value="auto">Automatic</option>
          <option value="imperial">Miles and mph</option>
          <option value="metric">Kilometres and km/h</option>
        </select>
      </label>
      {#if live?.active_game}
        <span role="status">{exportStatus}</span><button onclick={copySnapshot}>Copy JSON Snapshot</button>
      {/if}
    </div>
  </header>
  {#if error}<p class="error">{privacy.text(error)}</p>{/if}
  {#if live?.active_game}
    {@const vehicle: Reading[] = [
      ["Vehicle Speed", live.speed_kmh, "km/h", 0],
      ["Engine Speed", live.rpm, "RPM", 0],
      ["Gear", live.gear, undefined, 0],
      ["Max RPM", live.max_rpm, "RPM", 0],
    ]}
    {@const inputs: Reading[] = [
      ["Throttle", asPercent(live.inputs.throttle), "%", 0],
      ["Brake", asPercent(live.inputs.brake), "%", 0],
      ["Clutch", asPercent(live.inputs.clutch), "%", 0],
      ["Steering", asPercent(live.inputs.steering), "%", 0],
    ]}
    {@const controls: Reading[] = [
      ...(live.turns ? [
        ["Left Indicator Switch", Number(live.turns[0])],
        ["Right Indicator Switch", Number(live.turns[1])],
        ["Left Indicator Lamp", Number(live.left)],
        ["Right Indicator Lamp", Number(live.right)],
      ] as Reading[] : []),
      ["Range Selector", live.selectors[0] == null ? null : Number(live.selectors[0])],
      ["Splitter Selector", live.selectors[1] == null ? null : Number(live.selectors[1])],
      ["Wipers", live.truck_wipers == null ? null : Number(live.truck_wipers)],
      ["Light Position", live.truck_lights],
    ].filter((row) => row[1] != null) as Reading[]}
    {@const { timing, details } = gameGroups(live.extra, showMore)}
    <div class="panel summary">
      {#if cover}
        <img src={cdn + cover.file} alt=""
          onerror={(event) => { if (event.currentTarget.src !== cover.source) event.currentTarget.src = cover.source; }} />
      {/if}
      <div>
        <span class="status" class:connected={live.connected} class:stale={!live.connected}>{status}</span>
        <h2>{live.active_game}</h2>
        <p>{privacy.text(live.note)}</p>
        <p>Active preset <strong>{preset}</strong></p>
      </div>
    </div>

    <div class="overview">
      <section class="panel"><h2>Vehicle</h2>{@render readings(vehicle)}</section>
      {#if inputs.some(([, value]) => value != null)}
        <section class="panel"><h2>Driver Inputs</h2>{@render readings(inputs)}</section>
      {/if}
    </div>
    {#if timing}
      <section class="panel"><h2>{timing.title}</h2>{@render readings(timing.rows)}</section>
    {/if}
    {#if live.has_more_telemetry || details.length || controls.length || live.native_channels.length || Object.keys(live.metadata).length}
      <div class="details-control">
        <button aria-expanded={showMore} aria-controls="telemetry-details" onclick={() => { showMore = !showMore; void refresh(); }}>
          {showMore ? "Show Less Telemetry" : "Show More Telemetry"}
        </button>
      </div>
      <div id="telemetry-details" class="details-content" hidden={!showMore}>
        {#if showMore}
          {#if details.length || controls.length}
            <div class="game-groups">
              {#if controls.length}
                <section class="panel"><h2>Vehicle Controls</h2>{@render readings(controls)}</section>
              {/if}
              {#each details as group (group.title)}
                <section class="panel"><h2>{group.title}</h2>{@render readings(group.rows)}</section>
              {/each}
            </div>
          {/if}
          {#if Object.keys(live.metadata).length}
            <section class="panel">
              <h2>Game and Session Details</h2>
              <dl class="readings">
                {#each Object.entries(live.metadata) as [label, value] (label)}
                  <div class="reading"><dt>{label}</dt><dd title={value}>{value}</dd></div>
                {/each}
              </dl>
            </section>
          {/if}
          {#if live.native_channels.length}
            <section class="panel">
              <h2>Native Channels ({live.native_channels.length})</h2>
              <label>Find a Channel <input type="search" bind:value={search} placeholder="Name or Unit" /></label>
              <dl class="readings">
                {#each native as channel (channel.id)}
                  <div class="reading" title={channel.id}>
                    <dt>{channel.label}</dt><dd>{@render readingValue(channel.label + " " + channel.id, channel.value, channel.unit, 3)}</dd>
                  </div>
                {:else}<p>No channels match.</p>{/each}
              </dl>
            </section>
          {/if}
        {/if}
      </div>
    {/if}
  {:else}
    <div class="panel">
      <h2>Waiting for a Supported Game</h2>
      <p>Start a game with telemetry support and enter a driving session.</p>
      <button onclick={onGames}>Open Games Supported</button>
    </div>
  {/if}
</section>

<style>
  .telemetry {
    padding: 28px clamp(16px, 3vw, 36px) 48px;
    width: 100%;
    max-width: none;
    margin-inline: auto;
    min-width: 0;
    display: grid;
    gap: clamp(16px, 1.5vw, 28px);
    container-type: inline-size;
  }
  .page-header, .summary, .export { display: flex; align-items: center; gap: 18px; flex-wrap: wrap; }
  .page-header { justify-content: space-between; }
  h1, h2, p { margin: 0; }
  h2 { font-size: clamp(1.05rem, 1cqi, 1.35rem); font-weight: 650; }
  .summary h2 { font-size: clamp(1.25rem, 1.6cqi, 2rem); margin: 8px 0; }
  p, dt, small, .export span { color: var(--kmd-muted); }
  p + p { margin-top: 6px; }
  .panel {
    background: var(--panel);
    border: 1px solid var(--kmd-stroke);
    padding: clamp(16px, 1.45cqi, 28px);
    border-radius: 12px;
    min-width: 0;
  }
  .summary { gap: clamp(16px, 2cqi, 36px); }
  .summary img { width: clamp(180px, 16cqi, 340px); max-width: 100%; border-radius: 8px; }
  .status { display: inline-block; font-size: .85rem; padding: .28rem .7rem; border-radius: 999px; background: var(--kmd-raised); }
  .connected { background: var(--kmd-live-subtle); color: var(--kmd-live); }
  .stale { background: var(--kmd-warning-subtle); color: var(--kmd-warning); }
  .overview, .game-groups, .details-content { display: grid; gap: inherit; }
  .details-content[hidden] { display: none; }
  .details-control { display: flex; justify-content: flex-start; }
  .overview { grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr)); }
  .game-groups { grid-template-columns: repeat(auto-fit, minmax(min(100%, 470px), 1fr)); align-items: start; }
  .readings {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 155px), 1fr));
    gap: clamp(10px, 1cqi, 16px);
    margin: 12px 0 0;
  }
  .overview .readings { grid-template-columns: repeat(auto-fit, minmax(min(100%, 128px), 1fr)); }
  .reading {
    display: grid;
    grid-template-rows: 2.52rem minmax(1.55rem, 1fr);
    align-content: center;
    gap: 8px;
    height: clamp(108px, 6.2cqi, 138px);
    box-sizing: border-box;
    min-width: 0;
    padding: clamp(12px, 1.1cqi, 22px);
    background: var(--kmd-canvas);
    border: 1px solid var(--kmd-stroke);
    border-radius: 9px;
  }
  dt {
    font-size: .9rem;
    line-height: 1.4;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  dd {
    margin: 0;
    font-size: clamp(1.3rem, 1.5cqi, 2.2rem);
    font-weight: 650;
    line-height: 1.15;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small { margin-inline-start: 6px; font-size: .77rem; font-weight: 400; white-space: nowrap; }
  small.percent { margin-inline-start: 0; font-size: .65em; }
  @container (max-width: 840px) {
    .overview .readings { grid-template-columns: repeat(auto-fit, minmax(min(100%, 132px), 1fr)); }
  }
  label { display: block; margin-top: 14px; }
  .units { display: flex; align-items: center; gap: 8px; margin: 0; }
</style>
