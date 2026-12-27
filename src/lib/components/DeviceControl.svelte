<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";

  type Access = { enabled: boolean; code: string; paired: number };
  let access = $state<Access | null>(null);
  let error = $state("");

  async function ask(command: string, args?: Record<string, unknown>) {
    try {
      access = await invoke<Access>(command, args);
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
  <div class="heading">
    <span class="badge big"><Icon name="plug" size={20} /></span>
    <div><h2>Phone and Tablet Control</h2><small>Change presets and wheel settings from the KimDog app on your devices.</small></div>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if access}
    <label class="row-setting" class:on={access.enabled}>
      <span class="badge"><Icon name="bolt" /></span>
      <span class="words"><b>Allow Paired Devices to Control the Rig</b><small>Off, they can only show telemetry.</small></span>
      <input type="checkbox" checked={access.enabled} onchange={(event) => void ask("set_device_control", { enabled: event.currentTarget.checked })} />
    </label>
    {#if access.enabled}
      <div class="pairing">
        <div>
          <small>Pairing Code</small>
          <strong>{access.code.slice(0, 3)} {access.code.slice(3)}</strong>
          <small>Enter it on the Rig page of the app. It changes after each use.</small>
        </div>
        <button class="btn" disabled={access.paired === 0} onclick={() => void ask("forget_control_devices")}>
          Forget {access.paired} Paired
        </button>
      </div>
    {/if}
  {/if}
</section>

<style>
  .pairing { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; padding: 6px 4px 0; }
  .pairing div { display: grid; gap: 4px; }
  .pairing strong { font-size: 30px; letter-spacing: 0.12em; font-variant-numeric: tabular-nums; }
  .pairing small { color: var(--kmd-muted); }
</style>
