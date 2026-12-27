<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { clock } from "../units.svelte";
  import Icon from "./Icon.svelte";

  type Device = { id: string; name: string; pairedAt: number; lastUsed: number; via: string; online: boolean };
  type Access = { enabled: boolean; code: string; paired: number; devices: Device[] };
  let access = $state<Access | null>(null);
  let error = $state("");
  // Both stay off screen until asked for, so a stream or screen share does not give them away.
  let showCode = $state(false);
  let qr = $state("");

  const hide = () => { showCode = false; qr = ""; };
  const when = (seconds: number) => clock(seconds * 1000, { day: "numeric", month: "short" });
  const about = (device: Device) => [
    device.online ? `Connected now${device.via ? ` by ${device.via}` : ""}` : device.lastUsed ? `Last used ${when(device.lastUsed)}` : "Not used since it was paired",
    device.pairedAt ? `paired ${when(device.pairedAt)}` : "",
  ].filter(Boolean).join(" · ");

  async function ask(command: string, args?: Record<string, unknown>) {
    try {
      const next = await invoke<Access>(command, args);
      // A used code is replaced, which means a device has just paired.
      if (access && (next.code !== access.code || !next.enabled)) hide();
      access = next;
      error = "";
    } catch (reason) { error = String(reason); }
  }

  async function toggleQr() {
    if (qr) { qr = ""; return; }
    try {
      qr = `data:image/svg+xml;utf8,${encodeURIComponent(await invoke<string>("get_pairing_qr"))}`;
      error = "";
    } catch (reason) { error = String(reason); }
  }

  // The code changes when a device uses it, so keep what is on screen current.
  onMount(() => {
    void ask("get_device_control");
    const timer = window.setInterval(() => void ask("get_device_control"), 2000);
    return () => window.clearInterval(timer);
  });
</script>

<section class="card">
  <div class="head">
    <span class="badge big"><Icon name="plug" size={20} /></span>
    <div class="words"><h2>Phone and Tablet Control</h2><small>Change presets and wheel settings from the KimDog app on your devices.</small></div>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if access}
    <label class="switch-row">
      <span class="badge" class:on={access.enabled}><Icon name="bolt" /></span>
      <span class="words"><b>Allow Paired Devices to Control the Rig</b><small>Off, they can only show telemetry.</small></span>
      <input type="checkbox" checked={access.enabled} onchange={(event) => void ask("set_device_control", { enabled: event.currentTarget.checked })} />
    </label>
    {#if access.enabled}
      <div class="pairing">
        <div class="words">
          <small>Pairing Code</small>
          <strong aria-live="polite">{showCode ? `${access.code.slice(0, 3)} ${access.code.slice(3)}` : "••• •••"}</strong>
          <small>Scan the QR code from the app, or type the code in. Both hide again once a device pairs.</small>
        </div>
        <div class="actions">
          <button class="btn" aria-pressed={showCode} onclick={() => showCode = !showCode}>{showCode ? "Hide Code" : "Show Code"}</button>
          <button class="btn" aria-pressed={!!qr} onclick={() => void toggleQr()}>{qr ? "Hide QR Code" : "Show QR Code"}</button>
        </div>
        {#if qr}<img class="qr" src={qr} alt="QR code that pairs a device with this PC" width="220" height="220" />{/if}
      </div>
    {/if}
  {/if}
</section>

{#if access}
  <section class="card">
    <div class="head">
      <span class="badge big"><Icon name="info" size={20} /></span>
      <div class="words"><h2>Your Devices</h2><small>Phones and tablets paired with this PC.</small></div>
      {#if access.paired > 1}<button class="btn" onclick={() => void ask("forget_control_devices")}>Remove All</button>{/if}
    </div>
    {#each access.devices as device (device.id)}
      <div class="device">
        <span class="badge" class:on={device.online}><Icon name="plug" /></span>
        <span class="words"><b>{device.name}</b><small>{about(device)}</small></span>
        <button class="btn" onclick={() => void ask("remove_control_device", { id: device.id })}>Remove</button>
      </div>
    {:else}
      <small>No devices yet. Show the QR code above and scan it from the KimDog app.</small>
    {/each}
  </section>
{/if}

<style>
  .head, .switch-row, .device { display: flex; align-items: center; gap: 14px; }
  .head { margin-bottom: 10px; }
  .head h2 { margin: 0; }
  .words { display: grid; gap: 3px; flex: 1; min-width: 0; }
  small { color: var(--kmd-muted); font-size: 12.5px; }
  .badge { display: grid; place-items: center; width: 36px; height: 36px; flex-shrink: 0; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); color: var(--kmd-muted); }
  .badge.big, .badge.on { background: var(--kmd-accent-subtle); color: var(--kmd-accent); }
  .badge.big { width: 44px; height: 44px; border-radius: 13px; }
  .switch-row, .device { padding: 12px 0; border-top: 1px solid var(--kmd-stroke); }
  .switch-row { cursor: pointer; }
  .pairing { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; padding-top: 12px; border-top: 1px solid var(--kmd-stroke); }
  .pairing strong { font-size: 30px; letter-spacing: 0.12em; font-variant-numeric: tabular-nums; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .qr { display: block; margin-inline: auto; flex-basis: 220px; flex-grow: 0; padding: 12px; border-radius: 12px; background: #fff; }
  .error { color: var(--kmd-warning); }
</style>
