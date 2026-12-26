<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";
  import { every, rest, ui } from "../ui.svelte";

  type Telemetry = { active_game: string | null; connected: boolean };
  type Alert = { control: string; kind: string; message: string };

  let { onNavigate }: { onNavigate: (page: string) => void } = $props();
  let devices = $state<number | null>(null);
  let telemetry = $state<Telemetry | null>(null);
  let paused = $state<boolean | null>(null);
  let account = $state<{ name: string } | null>(null);
  let alerts = $state<Alert[]>([]);
  let error = $state("");

  async function refresh() {
    try {
      const [list, live, lights] = await Promise.all([
        invoke<{ connected: boolean }[]>("list_devices"),
        invoke<Telemetry>("get_live_game_telemetry"),
        invoke<boolean>("get_lights_paused"),
      ]);
      devices = list.filter((device) => device.connected).length;
      telemetry = live;
      ui.gaming = !!live.active_game;
      rest();
      paused = lights;
    } catch {
      devices = null;
      telemetry = null;
      paused = null;
    }
  }

  async function refreshAlerts() {
    try { alerts = await invoke<Alert[]>("get_input_alerts"); }
    catch { alerts = []; }
  }

  async function refreshAccount() {
    try { account = await invoke<{ name: string } | null>("account_profile"); }
    catch { account = null; }
  }

  async function toggleLights() {
    if (paused === null) return;
    error = "";
    try { paused = await invoke<boolean>("set_lights_paused", { paused: !paused }); }
    catch (reason) { error = String(reason); }
  }

  onMount(() => {
    void refresh();
    void refreshAccount();
    const stops = [every(1500, refresh), every(500, refreshAlerts), every(30_000, refreshAccount)];
    for (const event of ["focus", "blur"]) window.addEventListener(event, rest);
    document.addEventListener("visibilitychange", rest);
    return () => {
      stops.forEach((stop) => stop());
      for (const event of ["focus", "blur"]) window.removeEventListener(event, rest);
      document.removeEventListener("visibilitychange", rest);
    };
  });
</script>

{#if alerts.length}
  <div class="alerts" role="alert">
    {#each alerts as alert (alert.control + alert.kind)}<span>{alert.message}</span>{/each}
    <button onclick={() => onNavigate("pedals")}>Check pedals</button>
  </div>
{/if}
<footer aria-label="Rig status">
  <button onclick={() => onNavigate("devices")}>
    <i class:on={!!devices}></i>{devices === null ? "Devices unknown" : devices === 1 ? "1 device" : `${devices} devices`}
  </button>
  <button onclick={() => onNavigate("game-telemetry")}>
    <i class:on={telemetry?.connected}></i>
    {telemetry?.connected ? `Live · ${telemetry.active_game}` : telemetry?.active_game ? `${telemetry.active_game} · no feed` : "No game running"}
  </button>
  <button onclick={toggleLights} disabled={paused === null} title={paused ? "Resume wheel and ambient lights" : "Stop all wheel and ambient lights"}>
    <i class:on={paused === false} class:warn={paused}></i>{paused ? "Lights stopped · Resume" : "Stop all lights"}
  </button>
  {#if error}<span class="error">{privacy.text(error)}</span>{/if}
  <button class="account" onclick={() => onNavigate("settings")}>
    <i class:on={!!account}></i>{account ? (privacy.enabled ? "Signed in" : account.name) : "Offline · not signed in"}
  </button>
</footer>

<style>
  footer { display: flex; flex-shrink: 0; flex-wrap: wrap; align-items: center; gap: 4px; padding: 3px 8px; background: var(--kmd-navigation); border-top: 1px solid var(--kmd-stroke); font-size: 12px; }
  footer button { display: inline-flex; align-items: center; gap: 7px; background: transparent; border: 0; padding: 3px 9px; font-weight: 500; color: var(--kmd-muted); }
  footer button:hover:not(:disabled) { color: var(--kmd-text); background: var(--kmd-raised); }
  .account { margin-inline-start: auto; }
  i { width: 7px; height: 7px; border-radius: 50%; background: var(--kmd-stroke-hover); }
  i.on { background: var(--kmd-live); }
  i.warn { background: var(--kmd-warning); }
  .alerts { display: flex; flex-shrink: 0; flex-wrap: wrap; align-items: center; gap: 6px 16px; padding: 7px 16px; background: var(--kmd-warning-subtle); color: var(--kmd-warning); border-top: 1px solid var(--kmd-warning); font-size: 13px; }
  .alerts button { margin-inline-start: auto; padding: 3px 10px; }
  .error { color: var(--kmd-warning); }
</style>
