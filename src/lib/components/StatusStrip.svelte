<script lang="ts">
  // What is worth a glance from any page: the base and the game.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import { net, watchConnection } from "../offline.svelte";
  import NavIcon from "./NavIcon.svelte";
  import { privacy } from "../privacy.svelte";
  import { BANDS, bandOf, baseTemperatures, type BaseHealth } from "../temperatures";
  import { speedOf, speedUnit, temperature } from "../units.svelte";
  import { every, rest, ui } from "../ui.svelte";
  import { selected } from "../selected-device.svelte";

  type Device = { id: string; name: string; kind: string; connected: boolean };
  type Telemetry = {
    active_game: string | null; connected: boolean;
    rpm: number | null; max_rpm: number | null; speed_kmh: number | null; gear: number | null;
  };

  let { onNavigate }: { onNavigate: (page: string) => void } = $props();
  let devices = $state<Device[] | null>(null);
  let health = $state<BaseHealth | null>(null);
  let telemetry = $state<Telemetry | null>(null);
  let paused = $state<boolean | null>(null);
  let error = $state("");

  const base = $derived(devices?.some((device) => device.kind === "wheelbase"));
  // The parts take turns, motor first. One running warm stays up so it is not missed.
  const temperatures = $derived(baseTemperatures(health));
  let turn = $state(0);
  const shown = $derived.by(() => {
    const worst = temperatures.reduce((top, next) => (next.celsius > (top?.celsius ?? -Infinity) ? next : top), temperatures[0]);
    return worst && worst.celsius >= BANDS[1].below ? worst : temperatures[turn % temperatures.length];
  });
  const gear = $derived(telemetry?.gear == null ? "—" : telemetry.gear === -1 ? "R" : telemetry.gear === 0 ? "N" : String(telemetry.gear));
  const revs = $derived(telemetry?.rpm && telemetry.max_rpm ? Math.min(1, telemetry.rpm / telemetry.max_rpm) : 0);

  let reading = false;
  async function refresh() {
    if (reading) return;
    reading = true;
    try {
      const [list, lights, temps] = await Promise.all([
        invoke<Device[]>("list_devices"),
        invoke<boolean>("get_lights_paused"),
        invoke<BaseHealth | null>("get_base_health"),
      ]);
      devices = list.filter((device) => device.connected);
      paused = lights;
      health = temps;
    } catch {
      devices = null;
      health = null;
      paused = null;
    } finally {
      reading = false;
    }
  }

  // Speed and revs need a quicker look than the rest, but only while a game is running.
  let looks = 0;
  async function refreshGame() {
    if (!telemetry?.active_game && looks++ % 6) return;
    try {
      telemetry = await invoke<Telemetry>("get_live_game_telemetry");
      ui.gaming = !!telemetry.active_game;
      rest();
    } catch { telemetry = null; }
  }

  async function toggleLights() {
    if (paused === null) return;
    error = "";
    try { paused = await invoke<boolean>("set_lights_paused", { paused: !paused }); }
    catch (reason) { error = String(reason); }
  }

  onMount(() => {
    void refresh();
    void refreshGame();
    const stops = [watchConnection(), every(2000, refresh), every(250, refreshGame), every(4000, () => turn++)];
    for (const event of ["focus", "blur"]) window.addEventListener(event, rest);
    document.addEventListener("visibilitychange", rest);
    return () => {
      stops.forEach((stop) => stop());
      for (const event of ["focus", "blur"]) window.removeEventListener(event, rest);
      document.removeEventListener("visibilitychange", rest);
    };
  });
</script>

<footer aria-label="Rig Status">
  <button class="cell" title={devices?.map((device) => device.name).join("\n") || "No Devices Connected"} onclick={() => { selected.id = null; onNavigate("devices"); }}>
    <i class="state-dot" class:connected={!!devices?.length}></i>
    <span><small>Rig</small><b>{devices === null ? "Unknown" : devices.length === 1 ? "1 device" : `${devices.length} devices`}</b></span>
  </button>

  {#if base}
    {#if shown}
      <button class="cell temperature" style:--tone={bandOf(shown.celsius).colour}
        title={temperatures.map((item) => `${item.short}: ${temperature(item.celsius)}`).join("\n")} onclick={() => onNavigate("devices")}>
        <Icon name="thermometer" />
        <span><small>{shown.short} · {bandOf(shown.celsius).name}</small><b class="tone">{temperature(shown.celsius)}</b></span>
      </button>
    {/if}
  {/if}

  <button class="cell game" class:live={telemetry?.connected} onclick={() => onNavigate("game-telemetry")}>
    <NavIcon name="games" size={18} />
    <span>
      <small>{telemetry?.connected ? "Live" : telemetry?.active_game ? "No Feed" : "Game"}</small>
      <b>{telemetry?.active_game ?? "Not Running"}</b>
    </span>
    {#if telemetry?.connected}
      <em><b>{gear}</b><small>gear</small></em>
      <em><b>{telemetry.speed_kmh == null ? "—" : Math.round(speedOf(telemetry.speed_kmh))}</b><small>{speedUnit()}</small></em>
      <em class="revs">
        <b>{telemetry.rpm == null ? "—" : Math.round(telemetry.rpm)}</b><small>rpm</small>
        <u><s class:limit={revs > 0.9} style:transform="scaleX({revs})"></s></u>
      </em>
    {/if}
  </button>

  {#if !net.online}
    <span class="offline" role="status" title="The KimDog Studios server cannot be reached. Your devices, settings and presets keep working, with saved pictures. Sync and updates resume by themselves.">
      <i></i>Offline Mode
    </span>
  {/if}

  {#if error}<span class="error">{privacy.text(error)}</span>{/if}

  <button class="lights" class:stopped={paused} onclick={toggleLights} disabled={paused === null}
    title={paused ? "Turn the wheel and ambient lights back on" : "Turn Off All Wheel and Ambient Lights"}>
    <Icon name="power" size={16} />{paused ? "Start Lights" : "Stop Lights"}
  </button>
</footer>

<style>
  footer { display: flex; flex-shrink: 0; align-items: center; gap: 6px; min-width: 0; padding: 6px 10px; background: linear-gradient(90deg, color-mix(in srgb, var(--kmd-glow) 14%, transparent), transparent 30%), var(--kmd-navigation); border-top: 1px solid var(--kmd-stroke); }
  .cell { display: flex; align-items: center; gap: 9px; min-width: 0; height: 38px; padding: 0 12px; border: 1px solid var(--kmd-stroke); border-radius: 11px; background: color-mix(in srgb, var(--kmd-ink) 2.5%, transparent); box-shadow: none; color: var(--kmd-muted); text-align: start; white-space: nowrap; }
  .cell:hover:not(:disabled) { border-color: color-mix(in srgb, var(--kmd-glow) 55%, transparent); background: color-mix(in srgb, var(--kmd-glow) 10%, transparent); }
  .cell :global(svg) { flex: none; color: var(--kmd-accent); }
  .cell > span, em { display: grid; min-width: 0; line-height: 1.25; }
  small { font-size: 9px; font-weight: 700; letter-spacing: 0.12em; text-transform: uppercase; color: var(--kmd-muted); }
  b { overflow: hidden; text-overflow: ellipsis; font-size: 12.5px; color: var(--kmd-text); font-family: var(--font-numeric); }
  .state-dot { width: 8px; height: 8px; }
  .cell b.tone { color: var(--tone); }
  /* Wide enough for the longest name, so the bar does not shift as they take turns. */
  .temperature { min-width: 9.5rem; }
  .offline { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 12px; border: 1px solid color-mix(in srgb, var(--kmd-warning) 45%, transparent); border-radius: 11px; background: color-mix(in srgb, var(--kmd-warning) 12%, transparent); color: var(--kmd-warning); font-size: 12px; white-space: nowrap; }
  .offline i { width: 7px; height: 7px; border-radius: 50%; background: var(--kmd-warning); }
  .game { margin-inline-end: auto; gap: 12px; }
  .game.live { border-color: rgba(52, 226, 155, 0.35); }
  em { position: relative; justify-items: center; min-width: 42px; font-style: normal; }
  em b { font-size: 14px; }
  .revs { min-width: 74px; }
  u { position: absolute; inset: auto 0 -3px; height: 3px; overflow: hidden; border-radius: 2px; background: color-mix(in srgb, var(--kmd-ink) 8%, transparent); text-decoration: none; }
  s { display: block; height: 100%; transform-origin: left; background: linear-gradient(90deg, var(--kmd-accent-3), #c084fc); text-decoration: none; }
  s.limit { background: var(--kmd-danger); }
  /* The colour says what a click does: red stops, green starts. */
  .lights { display: inline-flex; align-items: center; gap: 8px; flex: none; height: 38px; padding: 0 14px; border: 1px solid var(--kmd-danger); border-radius: 11px; background: color-mix(in srgb, var(--kmd-danger) 16%, transparent); box-shadow: none; color: var(--kmd-danger); font-size: 12px; font-weight: 700; white-space: nowrap; }
  .lights:hover:not(:disabled) { border-color: var(--kmd-danger); background: var(--kmd-danger); color: #fff; }
  .lights.stopped { border-color: var(--kmd-live); background: var(--kmd-live-subtle); color: var(--kmd-live); }
  .lights.stopped:hover:not(:disabled) { border-color: var(--kmd-live); background: var(--kmd-live); color: #04130c; }
  /* A narrow window drops the extras before anything is cut off. */
  @media (max-width: 1150px) { .cell small { display: none; } em small { display: block; } }
  .error { color: var(--kmd-warning); font-size: 12px; }
</style>
