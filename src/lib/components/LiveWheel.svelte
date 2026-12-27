<script lang="ts">
  // The wheel as it is right now: raw steering input turned into degrees.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import DeviceArt from "./DeviceArt.svelte";
  import { hasPicture } from "../pictures.svelte";
  import { every } from "../ui.svelte";

  type Axis = { name: string; axis: string | null; percent: number; raw: number };
  type Inputs = { held: number[]; axes: Axis[] };
  let { baseId, rimName, range, away = false, numberOnly = false }: { baseId: string; rimName: string | undefined; range: number | null; away?: boolean; numberOnly?: boolean } = $props();

  let inputs = $state<Inputs | null>(null);
  let controller: string | null = null;
  let controllerFor = "";

  const steering = $derived(inputs?.axes.find((axis) => axis.axis === "x") ?? null);
  // -1 is full left lock, 1 is full right.
  const position = $derived(steering ? (steering.percent - 50) / 50 : 0);
  const degrees = $derived(steering && range ? position * range / 2 : null);
  const turned = $derived(degrees ?? position * 450);

  onMount(() => {
    let running = false;
    let lookedUp = 0;
    const stop = every(33, async () => {
      if (running || document.hidden) return;
      running = true;
      try {
        if (controllerFor !== baseId) { controller = null; inputs = null; controllerFor = baseId; lookedUp = 0; }
        // The controller list fills in a moment after startup, so keep asking for a while.
        if (!controller && Date.now() - lookedUp > 2000) {
          lookedUp = Date.now();
          controller = (await invoke<{ controller: string | null } | null>("get_device_details", { id: baseId }))?.controller ?? null;
        }
        if (controller) inputs = await invoke<Inputs | null>("get_device_inputs", { controller });
      } catch { inputs = null; }
      finally { running = false; }
    });
    return stop;
  });
</script>

<div class="live">
  <output class="degrees" class:gone={away} aria-label="Steering Angle">
    {#if away}—
    {:else if degrees !== null}{Math.round(degrees)}<small>°</small>
    {:else if steering}{Math.round(position * 100)}<small>%</small>
    {:else}—{/if}
  </output>
  {#if !numberOnly}
  <div class="art" style:transform={!away && hasPicture(rimName ?? "") ? `rotate(${turned}deg)` : null}>
    <DeviceArt kind="wheel" name={rimName ?? ""} {away} />
  </div>
  {/if}
</div>

<style>
  .live { display: grid; justify-items: center; gap: 12px; width: 100%; }
  .degrees { font-family: var(--font-numeric); font-size: clamp(44px, 5vw, 64px); font-weight: 700; line-height: 1; font-variant-numeric: tabular-nums; }
  .degrees.gone { opacity: 0.3; }
  .degrees small { font-size: .5em; color: var(--kmd-accent); }
  .art { width: min(240px, 80%); aspect-ratio: 1; transition: transform 40ms linear; filter: drop-shadow(0 14px 30px color-mix(in srgb, var(--kmd-glow) 28%, transparent)); }
</style>
