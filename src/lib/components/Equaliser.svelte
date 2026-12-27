<script lang="ts">
  import { typed } from "../typed-value";
  // The six force feedback bands. 100% leaves a band as the game sends it.
  let { values = $bindable() }: { values: Record<string, number> } = $props();
  const BANDS = [10, 15, 25, 40, 60, 100];
  const MAX = 400;
</script>

<div class="bands">
  {#each BANDS as hz, index (hz)}
    {@const key = `equalizerGain${index + 1}`}
    <label>
      <output use:typed>{values[key]}%</output>
      <span class="track">
        <i style:height={`${values[key] / MAX * 100}%`}></i>
        <em style:bottom={`${100 / MAX * 100}%`}></em>
        <input type="range" min="0" max={MAX} step="5" aria-label={`${hz} Hz`} bind:value={values[key]} />
      </span>
      <small>{hz} Hz</small>
    </label>
  {/each}
</div>

<style>
  .bands { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 8px; margin: 10px 0; }
  label { display: grid; justify-items: center; gap: 8px; min-width: 0; }
  output { font-size: 11px; color: var(--kmd-accent); font-family: var(--font-numeric); }
  small { color: var(--kmd-muted); font-size: 11px; }
  .track { position: relative; width: 26px; height: 230px; border-radius: 8px; background: color-mix(in srgb, var(--kmd-sink) 45%, transparent); box-shadow: inset 0 0 0 1px var(--kmd-stroke); overflow: hidden; }
  .track:focus-within { box-shadow: inset 0 0 0 2px var(--kmd-accent); }
  i { position: absolute; inset: auto 0 0; background: var(--ember); border-top: 3px solid #fff; }
  em { position: absolute; left: 0; right: 0; border-top: 1px dashed color-mix(in srgb, var(--kmd-ink) 50%, transparent); }
  input[type="range"] { position: absolute; inset: 0; width: 100%; height: 100%; min-width: 0; margin: 0; padding: 0; writing-mode: vertical-lr; direction: rtl; opacity: 0; cursor: ns-resize; }
</style>
