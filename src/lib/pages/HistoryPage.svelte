<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import { every } from "../ui.svelte";
  import { about, distanceText, duration, lapText, money, named, type Drive } from "../drives";
  import { clock } from "../units.svelte";
  import Spinner from "../components/Spinner.svelte";
  import Icon from "../components/Icon.svelte";
  import DriveDetail from "../components/DriveDetail.svelte";

  const DAYS = 14;
  let drives = $state<Drive[] | null>(null);
  let game = $state("");
  let shown = $state(10);
  let view = $state<"drives" | "stats">("drives");
  let error = $state("");
  let opened = $state<number | null>(null);

  let list = $state<HTMLElement>();
  let left = 0;
  const scroller = () => list?.closest<HTMLElement>(".content") ?? document.scrollingElement;

  function open(started: number) {
    left = scroller()?.scrollTop ?? 0;
    opened = started;
  }
  /** Back to the list, where it was left. */
  async function back() {
    opened = null;
    await tick();
    scroller()?.scrollTo({ top: left });
  }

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
    try { await invoke("remove_drive_history", { started }); opened = null; await load(); void sync(); }
    catch (reason) { error = String(reason); }
  }

  const games = $derived([...new Set((drives ?? []).map((drive) => drive.game))]);
  // A game whose last drive was deleted stops being a filter.
  const picked = $derived(games.includes(game) ? game : "");
  const listed = $derived((drives ?? []).filter((drive) => !picked || drive.game === picked));
  const sum = (list: Drive[], of: (drive: Drive) => number) => list.reduce((total, drive) => total + of(drive), 0);
  const chosen = $derived((drives ?? []).find((drive) => drive.started === opened));

  const midnight = (time: number) => new Date(time).setHours(0, 0, 0, 0);
  /** This week and the one before, to compare. Days are counted back from today. */
  const ago = (drive: Drive) => Math.round((midnight(Date.now()) - midnight(drive.started)) / 86_400_000);
  const week = $derived(listed.filter((drive) => ago(drive) < 7));
  const before = $derived(listed.filter((drive) => ago(drive) >= 7 && ago(drive) < 14));
  function compared(of: (drive: Drive) => number) {
    const then = sum(before, of);
    if (!then) return "";
    const change = Math.round((sum(week, of) / then - 1) * 100);
    return change === 0 ? "Same as the week before" : `${Math.abs(change)}% ${change > 0 ? "more" : "less"} than the week before`;
  }

  /** Time driven on each of the last days, oldest first. */
  const days = $derived(Array.from({ length: DAYS }, (_, index) => {
    const back = DAYS - 1 - index;
    const date = new Date(midnight(Date.now()));
    date.setDate(date.getDate() - back);
    const on = listed.filter((drive) => ago(drive) === back);
    return { date, seconds: sum(on, (drive) => drive.movingSeconds), drives: on.length };
  }));
  const busiest = $derived(Math.max(...days.map((day) => day.seconds), 1));
  const shortDay = (date: Date) => date.toLocaleDateString(undefined, { day: "numeric", month: "short" });

  // The fastest lap for each car at each track.
  const bests = $derived.by(() => {
    const found = new Map<string, Drive>();
    for (const drive of listed) {
      if (drive.bestLapSeconds === null) continue;
      const key = `${drive.game}|${drive.car}|${drive.track}`;
      const held = found.get(key);
      if (!held || drive.bestLapSeconds < held.bestLapSeconds!) found.set(key, drive);
    }
    return [...found.values()].sort((a, b) => b.started - a.started).slice(0, 5);
  });

  /** What has been driven the most, by car or truck. */
  const favourites = $derived.by(() => {
    const found = new Map<string, number>();
    for (const drive of listed) if (drive.car) found.set(drive.car, (found.get(drive.car) ?? 0) + drive.movingSeconds);
    return [...found].sort((a, b) => b[1] - a[1]).slice(0, 5);
  });
  const jobs = $derived(listed.filter((drive) => drive.earned));

  // The list, under a heading for each day.
  const groups = $derived.by(() => {
    const found: { day: number; title: string; drives: Drive[] }[] = [];
    for (const drive of listed.slice(0, shown)) {
      const day = midnight(drive.started);
      let group = found.at(-1);
      if (group?.day !== day) {
        const back = ago(drive);
        group = { day, title: back === 0 ? "Today" : back === 1 ? "Yesterday" : new Date(day).toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" }), drives: [] };
        found.push(group);
      }
      group.drives.push(drive);
    }
    return found;
  });
</script>

{#if chosen}
  {#key chosen.started}<DriveDetail drive={chosen} onClose={back} onDelete={remove} />{/key}
{:else}
<div class="page history" bind:this={list}>
  <header>
    <h1>Drive History</h1>
    {#if drives?.length}
      <div class="tools">
        <div class="filters" role="group" aria-label="View">
          <button type="button" aria-pressed={view === "drives"} onclick={() => (view = "drives")}>Drives</button>
          <button type="button" aria-pressed={view === "stats"} onclick={() => (view = "stats")}>Stats</button>
        </div>
        {#if games.length > 1}
          <select aria-label="Game" value={picked} onchange={(event) => (game = event.currentTarget.value)}>
            <option value="">All Games</option>
            {#each games as name (name)}<option value={name}>{name}</option>{/each}
          </select>
        {/if}
      </div>
    {/if}
  </header>
  {#if synced}<p class="error">{synced}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if drives === null}
    {#if !error}<Spinner label="Reading your drives…" />{/if}
  {:else if !drives.length}
    <section class="card empty">
      <Icon name="history" size={34} />
      <h2>No drives yet</h2>
      <p>Start a supported game and drive for half a minute. It shows up here on its own.</p>
    </section>
  {:else if view === "stats"}
    <div class="totals">
      <div class="card"><span>Driving This Week</span><strong>{duration(sum(week, (drive) => drive.movingSeconds))}</strong>
        <small>{compared((drive) => drive.movingSeconds)}</small></div>
      <div class="card"><span>Distance This Week</span><strong>{distanceText(sum(week, (drive) => drive.distanceKm), picked)}</strong>
        <small>{compared((drive) => drive.distanceKm)}</small></div>
      <div class="card"><span>All Time</span><strong>{duration(sum(listed, (drive) => drive.movingSeconds))}</strong>
        <small>{distanceText(sum(listed, (drive) => drive.distanceKm), picked)}, {listed.length} {listed.length === 1 ? "drive" : "drives"}</small></div>
      {#if jobs.length}
        <div class="card"><span>Truck Jobs Paid</span><strong>{jobs.length}</strong>
          <small>{["American Truck Simulator", "Euro Truck Simulator 2"].map((name) => {
            const earned = sum(jobs.filter((drive) => drive.game === name), (drive) => drive.earned ?? 0);
            return earned ? money(earned, name) : "";
          }).filter(Boolean).join(" and ")} earned</small></div>
      {/if}
    </div>

    <section class="card">
      <h2>Last {DAYS} Days</h2>
      <div class="days">
        {#each days as day (day.date.getTime())}
          <div class="day" title="{shortDay(day.date)}: {day.drives ? `${duration(day.seconds)} over ${day.drives} ${day.drives === 1 ? 'drive' : 'drives'}` : 'no driving'}">
            <i style:height="{(day.seconds / busiest) * 100}%"></i>
          </div>
        {/each}
      </div>
      <div class="axis"><span>{shortDay(days[0].date)}</span><span>Longest day {duration(busiest)}</span><span>Today</span></div>
    </section>

    {#if bests.length || favourites.length}
      <div class="pair">
        {#if favourites.length}
          <section class="card">
            <h2>Most Driven</h2>
            <ul>
              {#each favourites as [car, seconds] (car)}<li class="row"><span>{named(car)}</span><b>{duration(seconds)}</b></li>{/each}
            </ul>
          </section>
        {/if}
        {#if bests.length}
          <section class="card">
            <h2>Best Laps</h2>
            <ul>
              {#each bests as drive (drive.started)}
                <li><button type="button" class="row" onclick={() => open(drive.started)}>
                  <span>{about(drive) || drive.game}</span><b class="time">{lapText(drive.bestLapSeconds!)}</b></button></li>
              {/each}
            </ul>
          </section>
        {/if}
      </div>
    {/if}

    <button type="button" class="delete-all" onclick={() => remove(null)}>Delete All Drives</button>
  {:else}
    {#if week.length}
      <p>This week: {duration(sum(week, (drive) => drive.movingSeconds))} and {distanceText(sum(week, (drive) => drive.distanceKm), picked)}.</p>
    {/if}
    <div class="list">
      {#each groups as group (group.day)}
        <h3>{group.title}</h3>
        <ul>
          {#each group.drives as drive (drive.started)}
            <li><button type="button" class="drive" onclick={() => open(drive.started)}>
              <span class="name"><strong>{drive.game}</strong>{#if about(drive)}<span>{about(drive)}</span>{/if}</span>
              <small>{clock(drive.started)}</small>
              <b>{duration(drive.movingSeconds)}</b>
              <b>{distanceText(drive.distanceKm, drive.game)}</b>
              <span class="more" aria-hidden="true">›</span>
            </button></li>
          {/each}
        </ul>
      {/each}
      {#if listed.length > shown}<button type="button" class="older" onclick={() => (shown += 20)}>Show More</button>{/if}
    </div>
  {/if}
</div>
{/if}

<style>
  .history { display: grid; align-content: start; gap: 12px; }
  .history > header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 4px; }
  h1 { margin: 0; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  p { margin: 0; color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
  .history .card { margin: 0; padding: 14px 16px; }
  h2 { margin: 0; font-size: 15px; }
  h3 { margin: 14px 0 0; color: var(--kmd-muted); font-size: 11px; letter-spacing: 0.1em; text-transform: uppercase; }
  .empty { display: grid; justify-items: center; gap: 8px; padding: 48px 16px !important; text-align: center; color: var(--kmd-muted); }
  .empty h2 { color: var(--kmd-text); }
  .filters { display: flex; flex-wrap: wrap; gap: 6px; }
  .filters button[aria-pressed="true"] { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); }
  .totals { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 12px; }
  .totals .card { display: grid; align-content: start; gap: 4px; }
  .totals span { color: var(--kmd-muted); font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; }
  .totals strong { font-size: 26px; font-variant-numeric: tabular-nums; }
  small { color: var(--kmd-muted); font-size: 11.5px; }
  .days { display: grid; grid-template-columns: repeat(14, minmax(0, 1fr)); gap: 4px; height: 90px; margin-top: 12px; border-bottom: 1px solid var(--kmd-stroke); }
  .day { display: flex; align-items: flex-end; justify-content: center; }
  .day:hover { background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); }
  .day i { width: min(28px, 100%); border-radius: 4px 4px 0 0; background: var(--kmd-accent); }
  .axis { display: flex; justify-content: space-between; margin-top: 6px; color: var(--kmd-muted); font-size: 11.5px; }
  .pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(340px, 1fr)); gap: 12px; }
  ul { display: grid; gap: 6px; margin: 10px 0 0; padding: 0; list-style: none; }
  li { min-width: 0; }
  .row { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; width: 100%; padding: 8px 12px; border: 0; border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); box-shadow: none; font-size: 13px; text-align: start; }
  .row span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row b { flex: none; font-variant-numeric: tabular-nums; }
  .time { color: var(--kmd-accent); }
  .drive { display: grid; grid-template-columns: minmax(0, 1fr) 70px 90px 80px 16px; align-items: center; gap: 12px; width: 100%; padding: 10px 12px; border: 1px solid transparent; border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); box-shadow: none; text-align: start; }
  .drive:hover, .drive:focus-visible { border-color: var(--kmd-accent); }
  .name { display: grid; gap: 2px; min-width: 0; }
  .name span { overflow: hidden; color: var(--kmd-muted); font-size: 12.5px; text-overflow: ellipsis; white-space: nowrap; }
  .drive b { font-size: 13px; font-variant-numeric: tabular-nums; text-align: end; }
  .more { color: var(--kmd-muted); font-size: 18px; }
  .list h3:first-child { margin-top: 4px; }
  .older { margin-top: 10px; }
  .delete-all { justify-self: start; }
  @media (max-width: 900px) { .drive { grid-template-columns: minmax(0, 1fr) 80px 16px; } .drive small, .drive b:nth-of-type(n + 2) { display: none; } }
</style>
