<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Game = { id: string; name: string; status: string; notes: string };
  type TelemetryStatus = {
    engine_ready: boolean;
    active_game: string | null;
    connected: boolean;
    feed_state: string;
    rpm: number | null;
    speed_kmh: number | null;
    gear: number | null;
    note: string;
    supported_games: Game[];
  };

  type GameConfig = {
    path: string;
    games: { name: string; rank: number; path: string; program: string }[];
  };

  let { windows }: { windows: boolean } = $props();
  let installing = $state(false);
  let installMessage = $state("");
  let installError = $state("");
  let installGame = $state("ats");
  let gameDirectory = $state("");

  async function install(event: SubmitEvent) {
    event.preventDefault();
    if (!windows || installing) return;
    installing = true;
    installMessage = "";
    installError = "";
    try {
      const destination = await invoke<string>("install_game_telemetry", { game: installGame, directory: gameDirectory.trim() || null });
      installMessage = (installGame.startsWith("fs") ? "Enable the MOZA telemetry mod for your save. " : "Start the game and enter a driving session. ") + destination;
    } catch (reason) { installError = String(reason); }
    finally { installing = false; }
  }

  let config = $state<GameConfig | null>(null);
  let configError = $state("");
  let status = $state<TelemetryStatus | null>(null);
  let loading = $state(true);
  let error = $state("");

  onMount(() => {
    void loadStatus();
    void loadConfig();
    const interval = window.setInterval(loadStatus, 2000);
    return () => window.clearInterval(interval);
  });

  async function loadConfig() {
    try {
      config = await invoke<GameConfig>("get_game_config");
    } catch (reason) {
      configError = String(reason);
    }
  }

  async function loadStatus() {
    try {
      status = await invoke<TelemetryStatus>("get_telemetry_status");
    } catch (reason) {
      error = String(reason);
    } finally {
      loading = false;
    }
  }
</script>

<div class="page">
  <header class="page-header">
    <h1>Game integrations</h1>
    <p class="sub">Telemetry sources and supported titles</p>
  </header>

  {#if loading}
    <p class="muted">Loading…</p>
  {:else if error}
    <p role="alert">{error}</p>
  {:else if status}
    <div class="status card">
      <div class="row"><span>Engine</span><span>{status.engine_ready ? "Ready" : "Unavailable on this platform"}</span></div>
      <div class="row"><span>Telemetry</span><span>{status.note}</span></div>
      <div class="row"><span>Feed status</span><span class="feed" class:weak={status.feed_state === "weak" || status.feed_state === "lost"}>{status.feed_state}</span></div>
      <div class="row"><span>Active game</span><span>{status.active_game ?? "—"}</span></div>
      {#if status.connected}
        <div class="row"><span>Engine RPM</span><span>{status.rpm ?? "—"}</span></div>
        <div class="row"><span>Speed</span><span>{status.speed_kmh == null ? "—" : status.speed_kmh.toFixed(1) + " km/h"}</span></div>
        <div class="row"><span>Gear</span><span>{status.gear ?? "—"}</span></div>
      {/if}
    </div>

    <h3>Game integrations from Master</h3>
    <div class="list">
      {#each status.supported_games as g}
        <div class="card game">
          <div>
            <div class="name">{g.name}</div>
            <div class="notes">{g.notes}</div>
          </div>
          <span class="badge">{g.status}</span>
        </div>
      {/each}
    </div>
  {/if}

  <form class="card install" onsubmit={install}>
    <h3>Install Windows telemetry feed</h3>
    {#if !windows}<p class="notes">Telemetry installation is available on Windows.</p>{/if}
    <fieldset disabled={!windows || installing}>
    <label>Game <select bind:value={installGame}>
      <option value="ats">American Truck Simulator</option><option value="ets2">Euro Truck Simulator 2</option>
      <option value="fs22">Farming Simulator 22</option><option value="fs25">Farming Simulator 25</option>
    </select></label>
    {#if !installGame.startsWith("fs")}<label>Game installation folder <input bind:value={gameDirectory} required /></label>{/if}
    <button disabled={installing}>{installing ? "Installing…" : "Install telemetry"}</button>
    </fieldset>
    {#if installMessage}<p role="status">{installMessage}</p>{/if}
    {#if installError}<p role="alert">{installError}</p>{/if}
  </form>

  {#if config}
    <details class="card config">
      <summary>Game configuration · {config.games.length} titles</summary>
      <p class="notes config-path">{config.path}</p>
      <table>
        <thead><tr><th>Game</th><th>Executable</th><th>Install path</th></tr></thead>
        <tbody>
          {#each config.games as game}
            <tr><td>{game.name}</td><td>{game.program || "—"}</td><td>{game.path || "—"}</td></tr>
          {/each}
        </tbody>
      </table>
    </details>
  {:else if configError}
    <p class="config" role="alert">{configError}</p>
  {/if}
</div>

<style>
  .feed { text-transform: capitalize; }
  .feed.weak { color: var(--kmd-warning); }
  fieldset { border: 0; padding: 0; display: grid; gap: 10px; justify-items: start; }
  .page { padding: 28px 32px 48px; max-width: 800px; }
  h1 { font-size: 24px; font-weight: 650; }
  .sub, .muted, .notes { color: var(--kmd-muted); }
  .sub { margin: 4px 0 20px; }
  h3 { font-size: 12px; text-transform: uppercase; letter-spacing: 0.6px; color: var(--kmd-muted); margin: 20px 0 10px; }
  .card { background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); padding: 14px 16px; }
  .status .row { display: flex; justify-content: space-between; padding: 6px 0; border-bottom: 1px solid var(--kmd-stroke); font-size: 13.5px; }
  .status .row:last-child { border-bottom: none; }
  .list { display: flex; flex-direction: column; gap: 8px; }
  .game { display: flex; justify-content: space-between; align-items: center; }
  .name { font-weight: 600; }
  .notes { font-size: 12.5px; margin-top: 2px; }
  .install { margin-top:16px;display:grid;gap:10px; } .install h3 {margin:0;}
  .install button,.install input,.install select {color:var(--kmd-text);background:var(--kmd-raised);border:1px solid var(--kmd-stroke);padding:6px 9px;border-radius:6px;}
  .install button {justify-self:start;}
  .config { margin-top: 16px; overflow-x: auto; }
  summary { cursor: pointer; font-weight: 600; }
  .config-path { margin: 8px 0 12px; overflow-wrap: anywhere; }
  table { width: 100%; border-collapse: collapse; text-align: left; font-size: 13px; }
  td, th { padding: 8px; border-bottom: 1px solid var(--kmd-stroke); overflow-wrap: anywhere; }
  .badge { font-size: 11px; text-transform: uppercase; padding: 4px 8px; border-radius: 999px; background: var(--kmd-raised); color: var(--kmd-muted); }
</style>
