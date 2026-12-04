<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import artwork from "../game-artwork.json";
  import { privacy } from "../privacy.svelte";

  type Live = {
    active_game: string | null; connected: boolean; feed_state: string; note: string;
    rpm: number | null; max_rpm: number | null; speed_kmh: number | null; gear: number | null;
    turns: [boolean, boolean] | null; selectors: [boolean | null, boolean | null];
    truck_lights: number | null; truck_wipers: boolean | null;
  };

  let { onGames }: { onGames: () => void } = $props();
  let live = $state<Live>();
  let preset = $state("—");
  let error = $state("");
  let reading = false;
  const images: Record<string, { file: string; source: string }> = artwork;
  const cover = $derived(live?.active_game ? images[live.active_game] : undefined);
  const rpm = $derived(live?.rpm != null && live.max_rpm ? live.rpm / live.max_rpm : null);
  const gear = $derived(live?.gear === -1 ? "R" : live?.gear === 0 ? "N" : live?.gear ?? "—");
  const status = $derived(live?.connected ? "Live" : ({
    unavailable: "Unavailable", waiting: "Waiting for feed", weak: "Weak signal", lost: "Feed lost",
  } as Record<string, string>)[live?.feed_state ?? ""] ?? "Standby");

  function refreshPreset() {
    void invoke<string>("get_active_game_preset").then((value) => preset = value).catch(() => preset = "—");
  }

  async function refresh() {
    if (reading || document.hidden) return;
    reading = true;
    try {
      const next = await invoke<Live>("get_live_game_telemetry");
      if (next.active_game !== live?.active_game) refreshPreset();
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
    const feed = window.setInterval(refresh, 50);
    const profiles = window.setInterval(refreshPreset, 1500);
    return () => { window.clearInterval(feed); window.clearInterval(profiles); };
  });

  const onOff = (value: boolean | null | undefined) => value == null ? "—" : value ? "On" : "Off";
</script>

<section class="page">
  <h1>Game Telemetry</h1>
  {#if error}<p class="error">{privacy.text(error)}</p>{/if}
  {#if live?.active_game}
    <div class="card summary">
      {#if cover}
        <img src={"https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/" + cover.file}
          alt="" onerror={(event) => { if (event.currentTarget.src !== cover.source) event.currentTarget.src = cover.source; }} />
      {/if}
      <div>
        <span class="status" class:connected={live.connected}>{status}</span>
        <h2>{live.active_game}</h2>
        <p>{privacy.text(live.note)}</p>
        <p>Active preset <strong>{preset}</strong></p>
      </div>
    </div>
    {#if live.connected}
      <div class="channels">
        <div class="card channel">
          <span>Engine RPM</span><strong>{live.rpm?.toLocaleString() ?? "—"}</strong>
          {#if rpm !== null}<meter min="0" max="1" value={Math.min(1, rpm)} aria-label="Engine RPM as a fraction of maximum"></meter>{/if}
        </div>
        <div class="card channel"><span>Speed</span><strong>{live.speed_kmh?.toFixed(1) ?? "—"} km/h</strong></div>
        <div class="card channel"><span>Gear</span><strong>{gear}</strong></div>
        {#if live.turns || live.selectors.some((value) => value != null) || live.truck_lights != null || live.truck_wipers != null}
          <div class="card channel">
            <span>Truck controls</span>
            {#if live.turns}<div>Left indicator {onOff(live.turns[0])} · Right indicator {onOff(live.turns[1])}</div>{/if}
            {#if live.selectors[0] != null}<div>Range selector {onOff(live.selectors[0])}</div>{/if}
            {#if live.selectors[1] != null}<div>Splitter selector {onOff(live.selectors[1])}</div>{/if}
            {#if live.truck_wipers != null}<div>Wipers {onOff(live.truck_wipers)}</div>{/if}
            {#if live.truck_lights != null}<div>Light position {live.truck_lights}</div>{/if}
          </div>
        {/if}
      </div>
    {/if}
  {:else}
    <div class="card summary">
      <div>
        <h2>Waiting for a supported game</h2>
        <p>Start a game with telemetry support and enter a driving session.</p>
        <button class="control" onclick={onGames}>Open Games Supported</button>
      </div>
    </div>
  {/if}
</section>

<style>
  .summary { display: flex; align-items: center; gap: 1.25rem; flex-wrap: wrap; }
  .summary img { max-width: min(260px, 100%); border-radius: 8px; }
  .summary h2 { margin: .5rem 0; }
  .summary p { margin: .4rem 0 .75rem; }
  .status { display: inline-block; padding: .2rem .65rem; border-radius: 999px; background: #393247; }
  .connected { background: #173e33; color: #a5e6cb; }
  .channels { display: grid; grid-template-columns: repeat(auto-fit, minmax(175px, 1fr)); gap: 1rem; margin-top: 1rem; }
  .channel { display: grid; gap: .55rem; align-content: start; font-variant-numeric: tabular-nums; }
  .channel strong { font-size: 1.65rem; }
  meter { width: 100%; accent-color: #b9a2ff; }
</style>
