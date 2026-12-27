<script lang="ts">
  // The top of every device page: the same name as its card, then how it is doing.
  import { onMount, type Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { branded } from "../device-labels";
  import { known } from "../device-status.svelte";
  import { every } from "../ui.svelte";

  type Device = { name: string; kind: string; connected?: boolean; firmware?: string | null; port?: string | null };

  // Give `kind` to follow whatever is plugged in, or `device` to show one in particular.
  let { title, kind, device, info, actions }: {
    title: string; kind?: string; device?: Device; info?: Snippet; actions?: Snippet;
  } = $props();

  let devices = $state<Device[] | null>(null);
  const found = $derived(device ?? (devices ?? []).filter((item) => item.kind === kind && item.connected !== false)
    .sort((a, b) => Number(branded(b.name)) - Number(branded(a.name)))[0]);
  const remembered = $derived(Object.values(known).filter((item) => item.kind === kind).sort((a, b) => b.lastSeen - a.lastSeen)[0]);
  const connected = $derived(!!found && found.connected !== false);

  onMount(() => {
    const read = () => invoke<Device[]>("list_devices").then((next) => devices = next).catch(() => devices = []);
    void read();
    return every(2000, read);
  });
</script>

<header class="device-head">
  <h1>{title}</h1>
  <span class="state" class:on={connected}>{connected ? "Connected" : devices === null && !device ? "Checking…" : "Disconnected"}</span>
  <strong>{found?.name ?? remembered?.name ?? "Nothing connected"}</strong>
  {#if found?.port}<span>{found.port}</span>{/if}
  {#if found?.firmware}<span>Firmware <b>{found.firmware}</b></span>{/if}
  {@render info?.()}
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
  .device-head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 20px; min-height: 56px; margin-bottom: 12px; padding: 9px 16px; border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); font-size: 12.5px; color: var(--kmd-muted); }
  h1 { margin: 0; font-size: 20px; }
  strong { color: var(--kmd-text); }
  .device-head :global(b) { color: var(--kmd-text); font-family: var(--font-numeric); }
  .state { padding: 2px 10px; border: 1px solid var(--kmd-danger); border-radius: 4px; color: var(--kmd-danger); font-size: 11.5px; font-weight: 700; }
  .state.on { border-color: var(--kmd-live); color: var(--kmd-live); }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-left: auto; }
</style>
