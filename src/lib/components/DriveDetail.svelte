<script lang="ts">
  // One drive, with how it went drawn out.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { about, distanceOf, distanceText, duration, lapText, money, speedText, speedUnit, type Drive, type Trace } from "../drives";
  import { bandOf } from "../temperatures";
  import { clock, degreesOf, temperature, temperatureUnit } from "../units.svelte";

  let { drive, onClose, onDelete }: { drive: Drive; onClose: () => void; onDelete: (started: number) => void } = $props();

  let trace = $state<Trace | null>(null);
  let loading = $state(true);
  /** The moment under the pointer, the same on every graph. */
  let at = $state<number | null>(null);

  let page = $state<HTMLElement>();

  onMount(() => {
    // Starts at the top, however far down the list the drive was.
    page?.scrollIntoView();
    void invoke<Trace | null>("get_drive_trace", { started: drive.started })
      .then((found) => trace = found).catch(() => {}).finally(() => loading = false);
  });

  type Chart = { title: string; unit: string; values: (number | null)[]; low: number; high: number };
  const charts = $derived.by(() => {
    const points = trace?.points ?? [];
    if (points.length < 2) return [] as Chart[];
    const chart = (title: string, unit: string, column: number, turn: (value: number) => number, floor?: number): Chart | null => {
      const values = points.map((point) => point[column] == null ? null : turn(point[column]!));
      const known = values.filter((value): value is number => value != null);
      // A game that does not send it shows no graph, and nor does a flat nothing.
      if (known.length < 2 || known.every((value) => value === 0)) return null;
      const least = Math.min(...known), most = Math.max(...known);
      const low = floor ?? least - 2, high = Math.max(most, low + 1);
      return { title, unit, values, low, high };
    };
    // Games send pedals as a fraction or out of a hundred.
    const share = (column: number) => Math.max(...points.map((point) => point[column] ?? 0)) <= 1.5 ? 100 : 1;
    return [
      chart("Speed", speedUnit(drive.game), 0, (kmh) => distanceOf(kmh, drive.game), 0),
      chart("Engine Speed", "rpm", 1, (rpm) => rpm, 0),
      chart("Throttle", "%", 2, (value) => value * share(2), 0),
      chart("Brake", "%", 3, (value) => value * share(3), 0),
      chart("Motor Temperature", temperatureUnit(), 5, degreesOf),
    ].filter((item): item is Chart => !!item);
  });

  const count = $derived(trace?.points.length ?? 0);
  const time = (index: number) => {
    const seconds = Math.round(index * (trace?.every ?? 1));
    return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
  };

  /** A line across 1000 by 100, broken where nothing was sent. */
  function path(chart: Chart) {
    let drawing = "", pen = false;
    chart.values.forEach((value, index) => {
      if (value == null) { pen = false; return; }
      const x = (index / (chart.values.length - 1)) * 1000;
      const y = 100 - ((value - chart.low) / (chart.high - chart.low)) * 100;
      drawing += `${pen ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`;
      pen = true;
    });
    return drawing;
  }

  function point(event: PointerEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    at = Math.round(Math.min(1, Math.max(0, (event.clientX - box.left) / box.width)) * (count - 1));
  }

  const laps = $derived(drive.lapTimes ?? []);
  const slowest = $derived(Math.max(...laps, 1));
  const fastest = $derived(Math.min(...laps));
  const stats = $derived([
    ["Driving", duration(drive.movingSeconds)],
    ["Distance", distanceText(drive.distanceKm, drive.game)],
    ["Top Speed", speedText(drive.topKmh, drive.game)],
    ["Average Speed", drive.movingSeconds > 0 ? speedText(drive.distanceKm / (drive.movingSeconds / 3600), drive.game) : ""],
    ["Laps", drive.laps ? String(drive.laps) : ""],
    ["Best Lap", drive.bestLapSeconds == null ? "" : lapText(drive.bestLapSeconds)],
    ["Job Paid", drive.earned ? money(drive.earned, drive.game) : ""],
  ].filter(([, value]) => value));
  const temperatures = $derived([["Motor", drive.peakMotor], ["MOSFET", drive.peakMosfet], ["Controller", drive.peakMcu]]
    .filter((item): item is [string, number] => item[1] != null));
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && onClose()} />

<div class="page drive-page" bind:this={page}>
    <button type="button" class="back" onclick={onClose}>‹ Drive History</button>
    <header>
      <div>
        <h2>{drive.game}</h2>
        <p>{about(drive)}</p>
        <small>{clock(drive.started, { weekday: "long", day: "numeric", month: "long" })}</small>
      </div>
      <button type="button" onclick={() => onDelete(drive.started)}>Delete This Drive</button>
    </header>

    <dl class="stats">
      {#each stats as [label, value] (label)}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}
      {#each temperatures as [label, value] (label)}
        <div><dt>{label} Peak</dt><dd style:color={bandOf(value).colour}>{temperature(value)}</dd></div>
      {/each}
    </dl>

    {#each charts as chart (chart.title)}
      {@const value = at == null ? null : chart.values[at]}
      <section>
        <div class="head">
          <h3>{chart.title}</h3>
          <span>
            {#if at != null}{value == null ? "—" : `${Math.round(value).toLocaleString()} ${chart.unit}`} at {time(at)}
            {:else}Up to {Math.round(chart.high).toLocaleString()} {chart.unit}{/if}
          </span>
        </div>
        <div class="plot" role="img" aria-label="{chart.title} over the drive" onpointermove={point} onpointerleave={() => at = null}>
          <svg viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true"><path d={path(chart)} /></svg>
          {#if at != null}<i style:left="{(at / (count - 1)) * 100}%"></i>{/if}
        </div>
      </section>
    {/each}
    {#if charts.length}
      <div class="axis"><span>0:00</span><span>{time(count - 1)} of driving</span></div>
    {:else if !loading}
      <p class="none">No graphs for this drive. One made on another PC gets them once that PC has opened Drive History.</p>
    {/if}

    {#if laps.length > 1}
      <section>
        <div class="head"><h3>Lap Times</h3><span>Fastest {lapText(fastest)}</span></div>
        <ol>
          {#each laps as seconds, index (index)}
            <li class:best={seconds === fastest}>
              <span>Lap {index + 1}</span>
              <i style:width="{(seconds / slowest) * 100}%"></i>
              <b>{lapText(seconds)}</b>
            </li>
          {/each}
        </ol>
      </section>
    {/if}
</div>

<style>
  .drive-page { display: grid; align-content: start; gap: 12px; }
  .back { justify-self: start; }
  section { padding: 14px 16px; border-radius: var(--radius); background: color-mix(in srgb, var(--kmd-ink) 3%, transparent); }
  header, .head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
  .head { align-items: baseline; margin-bottom: 6px; }
  h2 { margin: 0; font-size: 26px; }
  h3 { margin: 0; font-size: 13px; }
  p { margin: 4px 0; }
  small, .head span, .axis, .none { color: var(--kmd-muted); font-size: 12px; }
  .head span { font-variant-numeric: tabular-nums; }
  .stats { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 8px; margin: 0; }
  .stats div { padding: 10px 12px; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); }
  dt { color: var(--kmd-muted); font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; }
  dd { margin: 3px 0 0; font-size: 18px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .plot { position: relative; height: 120px; border-bottom: 1px solid var(--kmd-stroke); cursor: crosshair; touch-action: none; }
  svg { width: 100%; height: 100%; overflow: visible; }
  path { fill: none; stroke: var(--kmd-accent); stroke-width: 2; stroke-linejoin: round; vector-effect: non-scaling-stroke; }
  .plot i { position: absolute; top: 0; bottom: 0; width: 1px; background: color-mix(in srgb, var(--kmd-ink) 45%, transparent); pointer-events: none; }
  .axis { display: flex; justify-content: space-between; margin-top: -10px; }
  ol { display: grid; gap: 4px; margin: 0; padding: 0; list-style: none; font-size: 12.5px; }
  ol li { display: grid; grid-template-columns: 60px minmax(0, 1fr) 80px; align-items: center; gap: 10px; }
  ol span { color: var(--kmd-muted); }
  ol i { height: 8px; border-radius: 0 4px 4px 0; background: color-mix(in srgb, var(--kmd-ink) 22%, transparent); }
  ol b { text-align: end; font-variant-numeric: tabular-nums; }
  ol .best i { background: var(--kmd-accent); }
</style>
