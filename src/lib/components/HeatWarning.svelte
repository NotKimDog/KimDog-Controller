<script lang="ts">
  // Warns on any page when part of the base reaches the red band.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { BANDS, bandOf, baseTemperatures, type BaseHealth, type Reading } from "../temperatures";
  import { selected } from "../selected-device.svelte";
  import { every } from "../ui.svelte";
  import { notify } from "../notifications.svelte";
  import { temperature } from "../units.svelte";

  let { onNavigate }: { onNavigate: (page: string) => void } = $props();

  const HOT = BANDS[2].below;
  // A part must cool this far before it can warn again, so a reading on the line does not repeat.
  const REARM = HOT - 5;

  let hot = $state<Reading[]>([]);
  let dismissed = $state<string[]>([]);
  const shown = $derived(hot.filter((reading) => !dismissed.includes(reading.label)));

  onMount(() => {
    let reading = false;
    const read = async () => {
      if (reading) return;
      reading = true;
      try {
        const readings = baseTemperatures(await invoke<BaseHealth | null>("get_base_health"));
        const next = readings.filter((item) => item.celsius >= HOT);
        // Listed once as each part reaches the band, not on every reading.
        for (const item of next.filter((part) => !hot.some((was) => was.label === part.label))) {
          notify({ id: `heat:${item.label}`, icon: "info", title: "Wheel Base Running Hot", text: `${item.label} reached ${temperature(item.celsius)}`, page: "devices" }, "alert");
        }
        hot = next;
        const cooled = readings.filter((item) => item.celsius < REARM).map((item) => item.label);
        if (dismissed.some((label) => cooled.includes(label))) dismissed = dismissed.filter((label) => !cooled.includes(label));
      } catch { hot = []; }
      finally { reading = false; }
    };
    void read();
    return every(2000, read);
  });

  async function view() {
    try {
      const devices = await invoke<{ id: string; kind: string; connected: boolean }[]>("list_devices");
      selected.id = devices.find((device) => device.kind === "wheelbase" && device.connected)?.id ?? null;
    } catch { selected.id = null; }
    dismiss();
    onNavigate("devices");
  }

  function dismiss() {
    dismissed = [...new Set([...dismissed, ...shown.map((reading) => reading.label)])];
  }
</script>

{#if shown.length}
  <aside role="alert" style:--hot={bandOf(HOT).colour}>
    <strong>Your Wheel Base Is Running Hot</strong>
    <ul>
      {#each shown as reading (reading.label)}<li>{reading.label}<b>{temperature(reading.celsius)}</b></li>{/each}
    </ul>
    <p>Ease off the forces or take a break, and check the base has room to breathe.</p>
    <div>
      <button onclick={dismiss}>Dismiss</button>
      <button class="primary" onclick={view}>View Temperatures</button>
    </div>
  </aside>
{/if}

<style>
  aside { position: fixed; z-index: 45; right: 16px; bottom: 48px; width: 330px; display: grid; gap: 8px; padding: 14px 16px; border-radius: 12px; border: 1px solid var(--hot); border-left-width: 4px; background: var(--panel); box-shadow: var(--shadow); animation: slide-in 0.3s cubic-bezier(0.2, 0.7, 0.2, 1); }
  strong { color: var(--hot); font-size: 14px; }
  ul { list-style: none; padding: 0; margin: 0; display: grid; gap: 4px; font-size: 13px; }
  li { display: flex; justify-content: space-between; gap: 12px; }
  li b { color: var(--hot); font-family: var(--font-numeric); }
  p { margin: 0; font-size: 12px; color: var(--kmd-muted); }
  div { display: flex; justify-content: flex-end; gap: 8px; }
  @keyframes slide-in { from { opacity: 0; transform: translateX(40px); } }
</style>
