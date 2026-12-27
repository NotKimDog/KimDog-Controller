<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { every } from "../ui.svelte";
  import { bandOf } from "../temperatures";
  import { loadTelemetryUnits, usesMiles } from "../telemetry-units";
  import { clock, temperature } from "../units.svelte";
  import Spinner from "../components/Spinner.svelte";
  import Icon from "../components/Icon.svelte";

  type Drive = {
    started: number; ended: number; game: string; car: string; track: string;
    movingSeconds: number; distanceKm: number; topKmh: number; laps: number;
    bestLapSeconds: number | null;
    peakMotor: number | null; peakMosfet: number | null; peakMcu: number | null;
  };

  let drives = $state<Drive[] | null>(null);
  let game = $state("");
  let shown = $state(30);
  let error = $state("");
  const units = loadTelemetryUnits();

  async function load() {
    try { drives = await invoke<Drive[]>("get_drive_history"); error = ""; }
    catch (reason) { error = String(reason); }
  }
  // Opening the page also fetches drives from your other PCs.
  const sync = () => invoke("sync_drive_history").then(() => { synced = ""; }, (reason) => { synced = String(reason); });
  let synced = $state("");
  onMount(() => { void load(); void sync().then(load); return every(3000, load); });

  async function remove(started: number | null) {
    const question = started === null ? "Delete your whole drive history? This cannot be undone." : "Delete this drive? This cannot be undone.";
    if (!window.confirm(question)) return;
    try { await invoke("remove_drive_history", { started }); await load(); void sync(); }
    catch (reason) { error = String(reason); }
  }

  const games = $derived([...new Set((drives ?? []).map((drive) => drive.game))]);
  // A game whose last drive was deleted stops being a filter.
  const picked = $derived(games.includes(game) ? game : "");
  const listed = $derived((drives ?? []).filter((drive) => !picked || drive.game === picked));
  const total = (of: (drive: Drive) => number) => listed.reduce((sum, drive) => sum + of(drive), 0);
  const hottest = $derived(listed.reduce<number | null>((peak, drive) =>
    drive.peakMotor === null ? peak : Math.max(peak ?? drive.peakMotor, drive.peakMotor), null));

  // The fastest lap for each car at each track.
  const bests = $derived.by(() => {
    const found = new Map<string, Drive>();
    for (const drive of listed) {
      if (drive.bestLapSeconds === null) continue;
      const key = `${drive.game}|${drive.car}|${drive.track}`;
      const held = found.get(key);
      if (!held || drive.bestLapSeconds < held.bestLapSeconds!) found.set(key, drive);
    }
    return [...found.values()].sort((a, b) => b.started - a.started);
  });

  // Some games send file names, such as "ks_porsche_911_gt3". Names already written properly are left alone.
  const SHOUTED = new Set(["acs", "amg", "bmw", "gmc", "gt", "gtr", "jdm", "ktm", "mg", "rs", "rsr", "tvr", "vw"]);
  const named = (text: string) => {
    if (/[A-Z]/.test(text) && !text.includes("_")) return text;
    return text.split(/[_\-\s]+/).filter((word) => word && word !== "ks").map((word) => {
      const lower = word.toLowerCase();
      if (lower === "kimdog") return "KimDog";
      if (/^v\d/.test(lower)) return lower;
      // Model codes such as E36M3 or GT3, and a few makers.
      if (SHOUTED.has(lower) || /[a-z]\d/.test(lower)) return word.toUpperCase();
      return word.charAt(0).toUpperCase() + word.slice(1);
    }).join(" ");
  };
  const what = (drive: Drive) => [named(drive.car), named(drive.track)].filter(Boolean).join(" · ");
  const miles = (name: string) => usesMiles(units, name);
  // Totals across games follow the chosen units, or the game being looked at.
  const distance = (km: number, name: string) => {
    const value = miles(name) ? km / 1.609344 : km;
    return `${value.toFixed(value < 100 ? 1 : 0)} ${miles(name) ? "mi" : "km"}`;
  };
  const speed = (kmh: number, name: string) => `${Math.round(miles(name) ? kmh / 1.609344 : kmh)} ${miles(name) ? "mph" : "km/h"}`;
  function duration(seconds: number) {
    const minutes = Math.round(seconds / 60);
    return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
  }
  function lap(seconds: number) {
    const thousandths = Math.round(seconds * 1000);
    return `${Math.floor(thousandths / 60000)}:${((thousandths % 60000) / 1000).toFixed(3).padStart(6, "0")}`;
  }
  const when = (time: number) => clock(time, { weekday: "short", day: "numeric", month: "short" });
</script>

<div class="page history">
  <header>
    <h1>Drive History</h1>
    <p>Recorded while a game is sending telemetry. Kept on this PC, and on your KimDog account when you are signed in.</p>
    {#if synced}<p class="error">{synced}</p>{/if}
  </header>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if drives === null}
    {#if !error}<Spinner label="Reading your drives…" />{/if}
  {:else if !drives.length}
    <section class="card empty">
      <Icon name="history" size={34} />
      <h2>No drives yet</h2>
      <p>Start a supported game and drive for half a minute. It shows up here on its own.</p>
    </section>
  {:else}
    {#if games.length > 1}
      <div class="filters" role="group" aria-label="Game">
        <button type="button" aria-pressed={!picked} onclick={() => (game = "")}>All games</button>
        {#each games as name (name)}
          <button type="button" aria-pressed={picked === name} onclick={() => (game = name)}>{name}</button>
        {/each}
      </div>
    {/if}

    <div class="totals">
      <div class="card"><span>Time driving</span><strong>{duration(total((drive) => drive.movingSeconds))}</strong></div>
      <div class="card"><span>Distance</span><strong>{distance(total((drive) => drive.distanceKm), picked)}</strong></div>
      <div class="card"><span>Laps</span><strong>{total((drive) => drive.laps)}</strong></div>
      <div class="card"><span>Hottest motor</span>
        <strong style:color={hottest === null ? undefined : bandOf(hottest).colour}>{hottest === null ? "—" : temperature(hottest)}</strong></div>
    </div>

    {#if bests.length}
      <section class="card">
        <h2>Best laps</h2>
        <ul>
          {#each bests as drive (drive.started)}
            <li class="best"><strong class="time">{lap(drive.bestLapSeconds!)}</strong>
              <span>{what(drive) || drive.game}</span><small>{drive.game} · {when(drive.started)}</small></li>
          {/each}
        </ul>
      </section>
    {/if}

    <section class="card">
      <div class="head"><h2>Drives</h2><button type="button" onclick={() => remove(null)}>Delete All</button></div>
      <ul>
        {#each listed.slice(0, shown) as drive (drive.started)}
          <li class="drive">
            <div class="name"><strong>{drive.game}</strong><span>{what(drive) || "Car and track not sent by this game"}</span><small>{when(drive.started)}</small></div>
            <dl>
              <div><dt>Driving</dt><dd>{duration(drive.movingSeconds)}</dd></div>
              <div><dt>Distance</dt><dd>{distance(drive.distanceKm, drive.game)}</dd></div>
              <div><dt>Top speed</dt><dd>{speed(drive.topKmh, drive.game)}</dd></div>
              <div><dt>Laps</dt><dd>{drive.laps || "—"}</dd></div>
              <div><dt>Best lap</dt><dd>{drive.bestLapSeconds === null ? "—" : lap(drive.bestLapSeconds)}</dd></div>
              <div><dt>Motor peak</dt><dd style:color={drive.peakMotor === null ? undefined : bandOf(drive.peakMotor).colour}>{drive.peakMotor === null ? "—" : temperature(drive.peakMotor)}</dd></div>
            </dl>
            <button type="button" class="bin" aria-label="Delete this drive" title="Delete this drive" onclick={() => remove(drive.started)}><Icon name="trash" size={15} /></button>
          </li>
        {/each}
      </ul>
      {#if listed.length > shown}<button type="button" onclick={() => (shown += 30)}>Show More</button>{/if}
    </section>
  {/if}
</div>

<style>
  .history { display: grid; align-content: start; gap: 12px; }
  .history > header { margin-bottom: 4px; }
  p { margin: 0; color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
  .history .card { margin: 0; padding: 14px 16px; }
  h2 { margin: 0; font-size: 15px; }
  .empty { display: grid; justify-items: center; gap: 8px; padding: 48px 16px !important; text-align: center; color: var(--kmd-muted); }
  .empty h2 { color: var(--kmd-text); }
  .filters { display: flex; flex-wrap: wrap; gap: 6px; }
  .filters button[aria-pressed="true"] { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); }
  .totals { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 12px; }
  .totals .card { display: grid; gap: 4px; }
  .totals span, dt { color: var(--kmd-muted); font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; }
  .totals strong { font-size: 26px; font-variant-numeric: tabular-nums; }
  ul { display: grid; gap: 6px; margin: 10px 0 0; padding: 0; list-style: none; }
  li { border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); }
  .best { display: grid; grid-template-columns: 100px minmax(0, 1fr) auto; align-items: baseline; gap: 12px; padding: 8px 12px; }
  .time { color: var(--kmd-accent); font-size: 16px; font-variant-numeric: tabular-nums; }
  small { color: var(--kmd-muted); font-size: 11.5px; }
  .head { display: flex; align-items: center; justify-content: space-between; }
  .drive { display: grid; grid-template-columns: minmax(190px, 1fr) minmax(0, 2fr) auto; align-items: center; gap: 14px; padding: 10px 12px; }
  .name { display: grid; gap: 2px; min-width: 0; }
  .name span { overflow: hidden; font-size: 12.5px; text-overflow: ellipsis; white-space: nowrap; }
  dl { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 8px; margin: 0; }
  dd { margin: 2px 0 0; font-weight: 700; font-variant-numeric: tabular-nums; }
  .bin { display: grid; place-items: center; padding: 7px; }
  section > button { margin-top: 10px; }
  @media (max-width: 1100px) {
    .drive { grid-template-columns: minmax(0, 1fr) auto; }
    .drive dl { grid-column: 1 / -1; grid-row: 2; grid-template-columns: repeat(3, minmax(0, 1fr)); }
  }
</style>
