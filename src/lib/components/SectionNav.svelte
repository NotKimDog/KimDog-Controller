<script lang="ts">
  import { repeat } from "../ui.svelte";
  // The pages of one section: a column of device icons, or slanted tabs.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import { concern, known, watchTrouble, type State } from "../device-status.svelte";
  import type { Section } from "../sections";

  type NavItem = { id: string; label: string };

  let { section, items, currentPage, onNavigate }: {
    section: Section; items: NavItem[]; currentPage: string; onNavigate: (id: string) => void;
  } = $props();

  // Which hardware pages have their device plugged in right now.
  const kinds: Record<string, string> = {
    wheelbase: "wheelbase", "steering-wheel": "wheel", pedals: "pedals",
    shifter: "shifter", handbrake: "handbrake", stalks: "stalks",
  };
  let devices = $state<{ kind: string; manufacturer: string; connected: boolean }[]>([]);
  function status(id: string): [State | "", string] {
    const device = devices.find((item) => item.connected && item.kind === kinds[id]);
    if (device) {
      const why = concern(device);
      return why ? ["attention", why] : ["connected", "Connected"];
    }
    return Object.values(known).some((item) => item.kind === kinds[id]) ? ["disconnected", "Disconnected"] : ["", "Not connected"];
  }
  const short: Record<string, string> = {
    devices: "All devices", wheelbase: "Wheel base", "steering-wheel": "Wheel", pedals: "Pedals",
    shifter: "Shifter", handbrake: "Handbrake", stalks: "Stalks",
  };
  const pages = $derived(section.pages.flatMap((page) => items.filter((item) => item.id === page)));

  onMount(() => {
    const read = async () => {
      if (section.style !== "column") return;
      try { devices = await invoke("list_devices"); }
      catch { devices = []; }
    };
    void read();
    const timer = repeat(read, 1500);
    const stop = watchTrouble();
    return () => { timer?.(); stop(); };
  });
</script>

<nav class={section.style} aria-label={`${section.label} pages`}>
  {#each pages as item (item.id)}
    <button class:active={currentPage === item.id} aria-current={currentPage === item.id ? "page" : undefined}
      title={item.label} aria-label={item.label} onclick={() => onNavigate(item.id)}>
      {#if section.style === "column"}
        <Icon name={item.id} size={26} />
        <span>{short[item.id] ?? item.label}</span>
        {#if kinds[item.id]}
          {@const [state, why] = status(item.id)}
          <i class="state-dot {state}" title={why}></i>
        {/if}
      {:else}
        <span>{item.label}</span>
      {/if}
    </button>
  {/each}
</nav>

<style>
  .column { width: 108px; flex: 0 0 108px; display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 18px 0; overflow-y: auto; scrollbar-width: none; background: var(--kmd-canvas); border-right: 1px solid var(--kmd-stroke); }
  .column button { position: relative; display: grid; place-items: center; align-content: center; gap: 6px; width: 90px; height: 72px; flex-shrink: 0; padding: 0; background: transparent; border: 2px solid transparent; border-radius: 12px; box-shadow: none; color: var(--kmd-muted); }
  .column button:hover:not(:disabled) { color: var(--kmd-text); }
  .column button.active { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 14%, transparent); color: var(--kmd-accent); }
  .column span { font-size: 11px; font-weight: 600; line-height: 1.2; }
  i { position: absolute; top: 6px; right: 6px; width: 7px; height: 7px; }

  .tabs { display: flex; gap: 4px; padding: 14px clamp(18px, 3vw, 36px) 0; }
  .tabs button { min-width: 190px; padding: 10px 28px; border: 0; border-radius: 0; box-shadow: none; background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); color: var(--kmd-muted); clip-path: polygon(14px 0, 100% 0, calc(100% - 14px) 100%, 0 100%); }
  .tabs button.active { background: var(--ember); color: var(--kmd-accent-ink); font-weight: 700; }
  .tabs button:focus-visible { outline-offset: -4px; }
</style>
