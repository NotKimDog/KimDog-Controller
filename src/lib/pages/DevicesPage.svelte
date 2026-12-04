<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Device = {
    id: string;
    name: string;
    kind: string;
    connected: boolean;
    manufacturer: string;
    model: string;
    firmware?: string | null;
    port?: string | null;
  };

  let { safeMode = false }: { safeMode?: boolean } = $props();

  let devices = $state<Device[]>([]);
  let loading = $state(true);
  let scanning = $state(false);
  let message = $state("");
  let error = $state("");

  let reading = false;

  async function load() {
    if (scanning || reading) return;
    reading = true;
    try {
      const discovered = await invoke<Device[]>("list_devices");
      if (!scanning) devices = discovered.filter((device) => device.connected);
    } catch (reason) {
      if (!scanning) error = String(reason);
    } finally {
      reading = false;
      loading = false;
    }
  }

  onMount(() => {
    if (safeMode) { loading = false; return; }
    void load();
    const timer = window.setInterval(load, 1000);
    return () => window.clearInterval(timer);
  });

  async function scan() {
    scanning = true;
    message = "";
    error = "";
    try {
      devices = (await invoke<Device[]>("scan_devices")).filter((device) => device.connected);
      message =
        devices.length === 0
          ? "Scan complete. No devices were connected at the time of the scan."
          : `Scan complete. Found ${devices.length} connected device${devices.length === 1 ? "" : "s"}.`;
    } catch (e) {
      error = String(e);
      devices = [];
    } finally {
      loading = false;
      scanning = false;
    }
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <h1>Device Manager</h1>
      <p class="sub">Devices currently connected to this PC</p>
    </div>
    <button class="btn primary" onclick={scan} disabled={scanning || safeMode}>
      {scanning ? "Scanning…" : "Scan devices"}
    </button>
  </header>

  {#if safeMode}
    <p class="muted">Device scanning is disabled in Safe Mode.</p>
  {:else if loading}
    <p class="muted">Loading devices…</p>
  {:else if devices.length === 0}
    <div class="empty">
      <p>No devices connected</p>
      <p class="muted">Plug in your hardware to see it here.</p>
    </div>
  {:else}
    <div class="list">
      {#each devices as d (d.id)}
        <div class="device-card">
          <div class="left">
            <div class="kind">{d.kind.replace("_", " ")}</div>
            <div class="name">{d.name}</div>
            <div class="meta">
              {d.manufacturer} · {d.model}
              {#if d.firmware} · FW {d.firmware}{/if}
              {#if d.port} · {d.port}{/if}
            </div>
          </div>
          <div class="right">
            <span class="badge">Connected</span>
          </div>
        </div>
      {/each}
    </div>
  {/if}

  {#if message}
    <p class="msg">{privacy.text(message)}</p>
  {/if}
  {#if error}
    <p class="err">{privacy.text(error)}</p>
  {/if}
</div>

<style>
  .page { padding: 28px 32px 48px; max-width: 960px; }
  .page-header { display: flex; justify-content: space-between; align-items: flex-start; margin-bottom: 24px; }
  h1 { font-size: 24px; font-weight: 650; }
  .sub { color: var(--kmd-muted); margin-top: 4px; }
  .btn { padding: 8px 16px; border-radius: 8px; font-size: 13px; font-weight: 500; }
  .btn.primary { background: var(--kmd-accent); color: var(--kmd-canvas); }
  .btn.primary:disabled { opacity: 0.45; cursor: not-allowed; }
  .muted { color: var(--kmd-muted); }
  .empty { padding: 48px; text-align: center; background: var(--kmd-surface); border: 1px dashed var(--kmd-stroke); border-radius: var(--radius); }
  .list { display: flex; flex-direction: column; gap: 10px; }
  .device-card { display: flex; justify-content: space-between; align-items: center; padding: 16px 18px; background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); }
  .kind { font-size: 11px; text-transform: uppercase; letter-spacing: 0.6px; color: var(--kmd-muted); margin-bottom: 2px; }
  .name { font-weight: 600; font-size: 15px; }
  .meta { font-size: 12.5px; color: var(--kmd-muted); margin-top: 2px; }
  .badge { font-size: 12px; padding: 4px 10px; border-radius: 999px; background: rgba(34, 197, 94, 0.15); color: var(--kmd-live); }
  .msg { margin-top: 16px; font-size: 13px; color: var(--kmd-accent); }
  .err { margin-top: 12px; font-size: 13px; color: var(--kmd-warning); }
</style>
