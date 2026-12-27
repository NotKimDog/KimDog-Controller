<script lang="ts" module>
  type Art = { picture: string; numbers: string | null };
  // The pictures are large, so each is asked for once.
  const loaded = new Map<string, Promise<Art | null>>();
</script>

<script lang="ts">
  import { rig } from "../rig-cache.svelte";
  import { repeat } from "../ui.svelte";
  // A large picture of a wheel or stalk, with button numbers that light as you press.
  import { invoke } from "@tauri-apps/api/core";
  import { buttonMap } from "../button-maps";
  import { cdnArt } from "../pictures.svelte";
  import DeviceArt from "./DeviceArt.svelte";

  type Device = { id: string; kind: string; name: string };
  let { kind, name, held = $bindable([]) }: { kind: "wheel" | "stalks"; name: string; held?: number[] } = $props();

  let art = $state<Art | null>(null);
  // Off each time the page opens, as in Pit House.
  let numbers = $state(false);
  let lamps = $state(false);
  let colours = $state<string[]>([]);
  const map = $derived(buttonMap(name));

  $effect(() => {
    const wanted = name;
    let request = loaded.get(wanted);
    if (!request) {
      // The user's own Pit House first, then the copy on the CDN.
      request = invoke<Art | null>("get_device_art", { name: wanted }).catch(() => null)
        .then((found) => found ?? cdnArt(wanted));
      loaded.set(wanted, request);
    }
    art = null;
    void request.then((found) => { if (wanted === name) art = found; });
  });

  // Held buttons come from the device's own game controller.
  $effect(() => {
    const wanted = kind;
    let controller: string | null = null;
    let busy = false;
    let looked = 0;
    const timer = repeat(async () => {
      if (busy) return;
      busy = true;
      try {
        if (!controller && performance.now() - looked > 1500) {
          looked = performance.now();
          const devices = await invoke<Device[]>("list_devices");
          const device = devices.find((item) => item.kind === wanted || (wanted === "stalks" && /stalk/i.test(item.name)));
          if (device) controller = (await invoke<{ controller: string | null } | null>("get_device_details", { id: device.id }))?.controller ?? null;
        }
        const inputs = controller ? await invoke<{ held: number[] } | null>("get_device_inputs", { controller }) : null;
        if (!inputs) controller = null;
        const next = inputs?.held ?? [];
        if (next.join() !== held.join()) held = next;
      } catch { controller = null; }
      finally { busy = false; }
    }, 60);
    return () => timer?.();
  });

  async function showLamps(on: boolean) {
    lamps = on;
    if (!on || colours.length) return;
    colours = [...(rig.buttons?.colours ?? [])];
    if (colours.length) return;
    try { colours = (await invoke<{ colours: string[] } | null>("get_wheel_buttons"))?.colours ?? []; }
    catch { /* The numbers still show without the colours. */ }
  }
</script>

<div class="stage">
  {#if art && map}
    <div class="toggles">
      {#if map.lights}
        <label><input type="checkbox" checked={lamps} onchange={(event) => showLamps(event.currentTarget.checked)} /> LED Numbers</label>
      {/if}
      <label><input type="checkbox" bind:checked={numbers} /> Button Numbers</label>
    </div>
    <svg viewBox={map.view.join(" ")} role="img" aria-label={`${name} with its button numbers`} style="--unit:{map.radius}px">
      <image href={art.picture} onerror={() => art = null} x={map.picture.x} y={map.picture.y} width={map.picture.width} height={map.picture.height} />
      {#if numbers}
        {#each map.callouts as callout (callout.button)}
          {@const on = held.includes(callout.button)}
          {#if callout.line}
            <polyline class:on points={callout.line.map((point) => point.join(",")).join(" ")} />
            <circle class="dot" class:on cx={callout.line[callout.line.length - 1][0]} cy={callout.line[callout.line.length - 1][1]} r={map.radius * 0.3} />
          {/if}
        {/each}
        {#each map.callouts as callout (callout.button)}
          <g class="number" class:on={held.includes(callout.button)}>
            <circle cx={callout.x} cy={callout.y} r={map.radius} />
            {#if callout.arrow !== undefined}
              <path class="arrow" d="M0 {-map.radius * 1.4}l{map.radius * 0.35} {map.radius * 0.3}h{-map.radius * 0.7}z"
                transform="translate({callout.x} {callout.y}) rotate({callout.arrow})" />
            {/if}
            <text x={callout.x} y={callout.y + map.radius * 0.39} style="font-size:{map.radius * 1.12}px">{callout.button}</text>
          </g>
        {/each}
      {/if}
      {#if lamps && map.lights}
        {@const at = map.lights.indicators}
        <polyline class="pointer" points={`${at.x},${at.y + 40} ${at.x},${at.y + 190}`} />
        {#each { length: 10 } as _, index}
          <g class="lamp">
            <circle cx={at.x + (index - 4.5) * 68} cy={at.y} r="30" />
            <text x={at.x + (index - 4.5) * 68} y={at.y + 11}>{index + 1}</text>
          </g>
        {/each}
        {#each map.lights.buttons as [x, y], index}
          <g class="lamp">
            <rect x={x - 27} y={y - 18} width="54" height="36" rx="7" style={colours[index] && colours[index] !== "#000000" ? `fill:${colours[index]}` : ""} />
            <text {x} y={y + 11}>{index + 1}</text>
          </g>
        {/each}
      {/if}
    </svg>
    <p>Press something on the device and its number lights up. Pictures © Moza Racing.</p>
  {:else if art?.numbers}
    <div class="toggles"><label><input type="checkbox" bind:checked={numbers} /> Button Numbers</label></div>
    <!-- Pit House's own numbers, which share the picture's height. -->
    <div class="overlaid">
      <img class="wheel" src={art.picture} alt={name} onerror={() => art = null} />
      {#if numbers}<img src={art.numbers} alt="Button Numbers" onerror={(event) => event.currentTarget.remove()} />{/if}
    </div>
    {#if held.length}<p>Held: {held.join(", ")}</p>{/if}
    <p>Pictures © Moza Racing.</p>
  {:else}
    <div class="plain"><DeviceArt kind={kind === "stalks" ? "stalks" : "wheel"} {name} /></div>
    {#if held.length}
      <p>Held: {held.join(", ")}</p>
    {/if}
  {/if}
</div>

<style>
  .stage { display: grid; gap: 10px; width: 100%; }
  .toggles { display: flex; justify-content: flex-end; gap: 18px; font-size: 13px; }
  .toggles label { display: flex; align-items: center; gap: 8px; }
  svg { display: block; width: 100%; }
  polyline { fill: none; stroke: color-mix(in srgb, var(--kmd-ink) 35%, transparent); stroke-width: calc(var(--unit) * 0.12); }
  polyline.on, polyline.pointer { stroke: var(--kmd-accent); }
  .dot { fill: color-mix(in srgb, var(--kmd-ink) 60%, transparent); }
  .dot.on { fill: var(--kmd-accent); }
  .number circle { fill: #2b2f45; stroke: color-mix(in srgb, var(--kmd-ink) 45%, transparent); stroke-width: calc(var(--unit) * 0.08); }
  .arrow { fill: color-mix(in srgb, var(--kmd-ink) 55%, transparent); }
  .number.on circle { fill: var(--kmd-accent); stroke: #fff; }
  text { fill: #fff; font-weight: 700; text-anchor: middle; font-family: var(--font-numeric); }
  .lamp circle, .lamp rect { fill: var(--kmd-accent); }
  .lamp text { font-size: 30px; paint-order: stroke; stroke: rgba(0, 0, 0, 0.6); stroke-width: 5px; }
  .overlaid { position: relative; width: 100%; aspect-ratio: 1843 / 1440; }
  .overlaid img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .plain { width: 100%; max-width: 520px; aspect-ratio: 4 / 3; margin: 0 auto; }
  p { color: var(--kmd-muted); font-size: 12px; text-align: center; }
</style>
