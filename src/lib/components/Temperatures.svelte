<script lang="ts">
  import { BANDS, bandOf, type Reading } from "../temperatures";
  import { degreesOf, temperature, temperatureUnit } from "../units.svelte";

  let { readings, status }: { readings: Reading[]; status: string | null } = $props();
  let open = $state("");
</script>

<section class="panel">
  <h2>Temperatures</h2>
  <dl>
    {#each readings as reading (reading.label)}
      {@const band = bandOf(reading.celsius)}
      <div>
        <dt>
          {reading.label}
          <button type="button" class="info" aria-label={`What is ${reading.label.toLowerCase()}?`} aria-expanded={open === reading.label}
            onclick={() => (open = open === reading.label ? "" : reading.label)}
            onmouseenter={() => (open = reading.label)} onmouseleave={() => (open = "")} onblur={() => (open = "")}>i</button>
        </dt>
        <dd style:color={band.colour}><small>{band.name}</small> {temperature(reading.celsius)}</dd>
        {#if open === reading.label}<p class="tip" role="tooltip">{reading.info}</p>{/if}
      </div>
    {/each}
    {#if status}<div><dt>Base Status</dt><dd class="fault">{status}</dd></div>{/if}
  </dl>
  <ul aria-label="Colour Key">
    {#each BANDS as band, index (band.name)}
      <li><i style:background={band.colour}></i>{band.name}
        {index === 0 ? `under ${degreesOf(band.below)}` : Number.isFinite(band.below) ? `${degreesOf(BANDS[index - 1].below)}–${degreesOf(band.below) - 1}` : `${degreesOf(BANDS[index - 1].below)}+`} {temperatureUnit()}</li>
    {/each}
  </ul>
</section>

<style>
  .panel { min-width: 0; padding: 14px 16px; border: 1px solid transparent; border-radius: 6px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); }
  h2 { margin: 0 0 12px; padding-bottom: 10px; border-bottom: 1px solid var(--kmd-stroke); font-size: 15px; }
  dl { margin: 0; display: grid; gap: 9px; }
  dl div { position: relative; display: flex; justify-content: space-between; align-items: center; gap: 14px; font-size: 13px; }
  dt { display: flex; align-items: center; gap: 7px; color: var(--kmd-muted); }
  dd { margin: 0; font-family: var(--font-numeric); font-weight: 700; }
  dd small { font-family: inherit; font-weight: 500; opacity: 0.8; margin-inline-end: 6px; }
  .info { display: grid; place-items: center; width: 16px; height: 16px; min-height: 0; padding: 0; border-radius: 50%; border: 1px solid var(--kmd-stroke); font-size: 11px; font-style: italic; color: var(--kmd-muted); cursor: help; }
  .info:hover, .info:focus-visible { border-color: var(--kmd-accent); color: var(--kmd-accent); }
  .tip { position: absolute; z-index: 5; left: 0; right: 0; bottom: calc(100% + 6px); margin: 0; padding: 9px 12px; border-radius: 8px; border: 1px solid var(--kmd-accent); background: var(--kmd-surface); box-shadow: var(--shadow); font-size: 12px; line-height: 1.45; color: var(--kmd-text); pointer-events: none; }
  .fault { color: var(--kmd-warning); }
  ul { display: flex; flex-wrap: wrap; gap: 4px 12px; list-style: none; padding: 0; margin: 14px 0 0; font-size: 11px; color: var(--kmd-muted); }
  li { display: flex; align-items: center; gap: 5px; }
  li i { width: 8px; height: 8px; border-radius: 50%; }
</style>
