<script lang="ts">
  import { repeat } from "../ui.svelte";
  // Says so, on any page, when gear is plugged in or pulled out.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Spinner from "./Spinner.svelte";
  import { remember } from "../device-status.svelte";
  import { notify } from "../notifications.svelte";
  import { connectionTone } from "../sounds.svelte";

  type Device = { id: string; name: string; kind: string; manufacturer: string; connected: boolean };
  type Toast = { key: number; name: string; connected: boolean };

  let toasts = $state<Toast[]>([]);

  onMount(() => {
    // Gear on the base takes a few seconds to answer after startup.
    const settled = Date.now() + 6000;
    let known: Set<string> | null = null;
    let next = 0;
    let reading = false;
    const timers = new Set<number>();

    function announce(name: string, connected: boolean) {
      const key = ++next;
      connectionTone(connected);
      notify({ id: `device:${name}`, icon: "plug", title: name, text: connected ? "Connected" : "Disconnected", page: "devices" }, "none");
      toasts = [...toasts.filter((toast) => toast.name !== name), { key, name, connected }].slice(-4);
      const timer = window.setTimeout(() => {
        timers.delete(timer);
        toasts = toasts.filter((toast) => toast.key !== key);
      }, connected ? 3500 : 7000);
      timers.add(timer);
    }

    const read = async () => {
      if (reading) return;
      reading = true;
      try {
        const found = await invoke<Device[]>("list_devices");
        // Runs on every page, so gear is remembered wherever you are.
        remember(found);
        const names = new Set(found.filter((device) => device.connected).map((device) => device.name));
        if (known && Date.now() > settled) {
          for (const name of known) if (!names.has(name)) announce(name, false);
          for (const name of names) if (!known.has(name)) announce(name, true);
        }
        known = names;
      } catch {
      } finally {
        reading = false;
      }
    };

    void read();
    const poll = repeat(read, 800);
    return () => { poll?.(); timers.forEach(window.clearTimeout); };
  });
</script>

<ul aria-live="polite">
  {#each toasts as toast (toast.key)}
    <li class:connected={toast.connected}>
      {#if toast.connected}<b aria-hidden="true">✓</b>{:else}<Spinner size={20} />{/if}
      <div>
        <strong>{toast.name}</strong>
        <small>{toast.connected ? "Connected" : "Disconnected · Waiting for It to Come Back"}</small>
      </div>
    </li>
  {/each}
</ul>

<style>
  ul { position: fixed; z-index: 40; top: 48px; right: 16px; width: 320px; list-style: none; padding: 0; margin: 0; display: grid; gap: 8px; pointer-events: none; }
  li { display: flex; align-items: center; gap: 14px; padding: 12px 16px; border-radius: 12px; border: 1px solid var(--kmd-stroke); border-left: 3px solid var(--kmd-warning); background: var(--panel); box-shadow: var(--shadow); animation: slide-in 0.3s cubic-bezier(0.2, 0.7, 0.2, 1); }
  li.connected { border-left-color: var(--kmd-live); }
  b { display: grid; place-items: center; width: 22px; height: 22px; flex-shrink: 0; border-radius: 50%; background: var(--kmd-live); color: #06140d; font-size: 13px; animation: pop 0.4s cubic-bezier(0.2, 1.6, 0.4, 1); }
  div { display: grid; gap: 2px; min-width: 0; }
  strong { font-size: 13.5px; }
  small { font-size: 12px; color: var(--kmd-muted); }
  @keyframes slide-in { from { opacity: 0; transform: translateX(40px); } }
  @keyframes pop { from { transform: scale(0); } }
</style>
