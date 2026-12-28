<script lang="ts">
  import { briefly } from "../briefly.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Tile = { kind: string; x: number; y: number; w: number; h: number };
  type Dashboard = { name: string; tiles: Tile[] };

  const COLUMNS = 12;
  const ROWS = 8;
  // Kind, name, a sample of how it reads and the size it starts at.
  const KINDS: [string, string, string, number, number][] = [
    ["speed", "Speed", "128", 4, 3], ["gear", "Gear", "4", 4, 4], ["rpm", "RPM", "6,450", 4, 2],
    ["revs", "Rev Lights", "● ● ● ○ ○", 12, 1], ["pedals", "Pedals", "▮ ▮ ▯", 4, 2], ["gforce", "G-Force", "◎", 3, 3],
    ["flag", "Race Flag", "⚑", 4, 2], ["fuel", "Fuel", "32.5", 3, 2], ["fuel_per_lap", "Fuel Per Lap", "2.41", 3, 2],
    ["laps_left", "Laps of Fuel", "13.5", 3, 2], ["current_lap", "Current Lap", "1:12.450", 4, 2],
    ["last_lap", "Last Lap", "1:31.208", 4, 2], ["best_lap", "Best Lap", "1:30.911", 4, 2], ["delta", "Delta", "-0.214", 3, 2],
    ["position", "Position", "5", 3, 2], ["lap", "Lap", "7", 3, 2], ["water", "Water", "88", 3, 2], ["oil", "Oil", "96", 3, 2],
    ["boost", "Boost", "1.2", 3, 2], ["tyre_fl", "Front Left Tyre", "82°", 3, 2], ["tyre_fr", "Front Right Tyre", "84°", 3, 2],
    ["tyre_rl", "Rear Left Tyre", "79°", 3, 2], ["tyre_rr", "Rear Right Tyre", "80°", 3, 2], ["map", "Track Map", "〰", 4, 4],
  ];
  const describe = (kind: string) => KINDS.find(([id]) => id === kind) ?? KINDS[0];

  let dashboards = $state<Dashboard[]>([]);
  let at = $state(0);
  let picked = $state<number | null>(null);
  let pasted = $state("");
  let message = $state("");
  briefly(() => message, () => message = "");
  let error = $state("");
  let grid = $state<HTMLDivElement | null>(null);
  let drag: { tile: number; resize: boolean; x: number; y: number; start: Tile } | null = null;
  const board = $derived(dashboards[at] as Dashboard | undefined);

  onMount(async () => {
    try { dashboards = await invoke<Dashboard[]>("get_tablet_dashboards"); }
    catch (reason) { error = String(reason); }
  });

  async function save() {
    error = ""; message = "";
    try {
      await invoke("save_tablet_dashboards", { dashboards: $state.snapshot(dashboards) });
      message = "Saved. It shows on your tablet within a few seconds.";
    } catch (reason) { error = String(reason); }
  }

  function freeName(wanted: string) {
    const taken = new Set(dashboards.map((item) => item.name.trim().toLowerCase()));
    let name = wanted;
    for (let number = 2; taken.has(name.toLowerCase()); number++) name = `${wanted.slice(0, 17)} ${number}`;
    return name;
  }

  function add(tiles: Tile[] = [], name = "My Dashboard") {
    dashboards.push({ name: freeName(name), tiles });
    at = dashboards.length - 1;
    picked = null;
    void save();
  }

  function remove() {
    if (!board || !window.confirm(`Delete "${board.name}"? Your tablet will no longer show it.`)) return;
    dashboards.splice(at, 1);
    at = 0;
    picked = null;
    void save();
  }

  /** The first gap a tile of this size fits in, or the top corner over whatever is there. */
  function place(w: number, h: number) {
    for (let y = 0; y + h <= ROWS; y++) {
      for (let x = 0; x + w <= COLUMNS; x++) {
        const clear = board?.tiles.every((tile) => x + w <= tile.x || tile.x + tile.w <= x || y + h <= tile.y || tile.y + tile.h <= y);
        if (clear) return { x, y };
      }
    }
    return { x: 0, y: 0 };
  }

  function addTile(kind: string) {
    if (!board) return;
    const [, , , w, h] = describe(kind);
    board.tiles.push({ kind, w, h, ...place(w, h) });
    picked = board.tiles.length - 1;
    void save();
  }

  function removeTile(index: number) {
    board?.tiles.splice(index, 1);
    picked = null;
    void save();
  }

  const between = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));

  function change(tile: Tile, start: Tile, across: number, down: number, resize: boolean) {
    if (resize) {
      tile.w = between(start.w + across, 1, COLUMNS - start.x);
      tile.h = between(start.h + down, 1, ROWS - start.y);
    } else {
      tile.x = between(start.x + across, 0, COLUMNS - start.w);
      tile.y = between(start.y + down, 0, ROWS - start.h);
    }
  }

  function grab(event: PointerEvent, index: number, resize: boolean) {
    if (!board) return;
    event.preventDefault();
    event.stopPropagation();
    picked = index;
    drag = { tile: index, resize, x: event.clientX, y: event.clientY, start: { ...board.tiles[index] } };
    grid?.setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent) {
    const tile = drag && board?.tiles[drag.tile];
    if (!drag || !tile || !grid) return;
    const across = Math.round((event.clientX - drag.x) / (grid.clientWidth / COLUMNS));
    const down = Math.round((event.clientY - drag.y) / (grid.clientHeight / ROWS));
    change(tile, drag.start, across, down, drag.resize);
  }

  function drop() {
    if (!drag) return;
    drag = null;
    void save();
  }

  // Arrows move a tile, with Shift they resize it.
  function key(event: KeyboardEvent, index: number) {
    const tile = board?.tiles[index];
    if (!tile) return;
    if (event.key === "Delete" || event.key === "Backspace") { removeTile(index); return; }
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
    if (!step) return;
    event.preventDefault();
    change(tile, { ...tile }, step[0], step[1], event.shiftKey);
    void save();
  }

  async function share() {
    if (!board) return;
    error = "";
    try {
      await navigator.clipboard.writeText(JSON.stringify({ kimdogDashboard: 1, ...$state.snapshot(board) }));
      message = "Copied. Send it to a friend, who pastes it below.";
    } catch (reason) { error = String(reason); }
  }

  function bringIn() {
    error = "";
    try {
      const shared = JSON.parse(pasted);
      if (shared?.kimdogDashboard !== 1 || !Array.isArray(shared.tiles)) throw new Error("not a dashboard");
      add(shared.tiles, String(shared.name ?? "Shared").slice(0, 20));
      pasted = "";
    } catch { error = "That is not a shared KimDog Controller dashboard."; }
  }
</script>

<section class="card">
  <h2>Tablet Dashboards</h2>
  <small>Draw your own Drive pages. Your phone or tablet lists them beside its built-in ones.</small>
  <div class="row">
    {#each dashboards as item, index (index)}
      <button aria-pressed={index === at} onclick={() => { at = index; picked = null; }}>{item.name || "Unnamed"}</button>
    {/each}
    <button class="primary" disabled={dashboards.length >= 6} onclick={() => add()}>New Dashboard</button>
  </div>
  {#if message}<p class="success" role="status">{message}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

{#if board}
  <section class="card">
    <div class="row">
      <label>Name <input maxlength="20" bind:value={board.name} onchange={() => void save()} /></label>
      <button onclick={() => void share()}>Copy to Share</button>
      <button onclick={remove}>Delete Dashboard</button>
    </div>
    <div class="screen" bind:this={grid} onpointermove={move} onpointerup={drop} onpointercancel={drop} role="group" aria-label="Dashboard layout">
      {#each board.tiles as tile, index (index)}
        {@const kind = describe(tile.kind)}
        <div class="tile" class:picked={picked === index} role="button" tabindex="0"
          aria-label="{kind[1]}. Arrows move, Shift and arrows resize, Delete removes."
          style="left:{tile.x / COLUMNS * 100}%; top:{tile.y / ROWS * 100}%; width:{tile.w / COLUMNS * 100}%; height:{tile.h / ROWS * 100}%"
          onpointerdown={(event) => grab(event, index, false)} onkeydown={(event) => key(event, index)} onfocus={() => picked = index}>
          <div>
            <small>{kind[1]}</small>
            <b>{kind[2]}</b>
          </div>
          <button class="close" aria-label="Remove {kind[1]}" onpointerdown={(event) => event.stopPropagation()} onclick={() => removeTile(index)}>×</button>
          <span class="corner" aria-hidden="true" onpointerdown={(event) => grab(event, index, true)}></span>
        </div>
      {/each}
      {#if !board.tiles.length}<p class="empty">Add a tile from the list below.</p>{/if}
    </div>
    <small>Drag a tile to move it and its bottom right corner to resize it. The numbers are examples.</small>
    <div class="row">
      {#each KINDS as [id, name] (id)}
        <button onclick={() => addTile(id)}>+ {name}</button>
      {/each}
    </div>
  </section>
{/if}

<section class="card">
  <h2>Add a Shared Dashboard</h2>
  <div class="row">
    <input class="grow" placeholder="Paste what your friend sent you" bind:value={pasted} />
    <button disabled={!pasted.trim() || dashboards.length >= 6} onclick={bringIn}>Add</button>
  </div>
</section>

<style>
  h2 { margin: 0; }
  small { color: var(--kmd-muted); font-size: 12.5px; }
  .row { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin-top: 8px; }
  .row label { display: flex; align-items: center; gap: 8px; }
  .row button[aria-pressed="true"] { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 28%, transparent); }
  .grow { flex: 1; min-width: 220px; }
  .screen { position: relative; aspect-ratio: 16 / 9; margin: 10px 0 4px; border: 1px solid var(--kmd-stroke); border-radius: 14px; background: #000; touch-action: none; }
  .tile { position: absolute; padding: 3px; cursor: grab; container-type: size; }
  .tile > div { display: grid; place-content: center; justify-items: center; height: 100%; overflow: hidden; border: 1px solid rgba(255, 255, 255, 0.16); border-radius: 10px; background: #101116; color: #fff; }
  .tile.picked > div { border-color: var(--kmd-accent); }
  .tile small { color: #939bb0; font-size: clamp(9px, 14cqh, 13px); text-transform: uppercase; }
  .tile b { font-family: var(--font-numeric); font-size: min(38cqh, 22cqw); white-space: nowrap; }
  .close { position: absolute; top: 6px; right: 6px; display: none; width: 22px; height: 22px; padding: 0; border-radius: 50%; line-height: 1; }
  .tile:hover .close, .tile.picked .close { display: block; }
  .corner { position: absolute; right: 5px; bottom: 5px; width: 14px; height: 14px; border: solid var(--kmd-accent); border-width: 0 3px 3px 0; border-radius: 0 0 5px 0; cursor: nwse-resize; }
  .empty { position: absolute; inset: 0; display: grid; place-content: center; color: #939bb0; }
  p { margin: 6px 0 0; }
  .success { color: var(--kmd-live); }
  .error { color: var(--kmd-warning); }
</style>
