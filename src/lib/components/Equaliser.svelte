<script lang="ts">
  import { typed } from "../typed-value";
  // The six force feedback bands. 100% leaves a band as the game sends it.
  let { values = $bindable() }: { values: Record<string, number> } = $props();
  const BANDS = [10, 15, 25, 40, 60, 100];
  const MAX = 400;
  const MARKS = [0, 50, 100, 200, 300, 400];

  const bands = $derived(BANDS.map((hz, index) => {
    const key = `equalizerGain${index + 1}`;
    return { hz, key, value: values[key], x: (index + 0.5) / BANDS.length * 100, y: 100 - values[key] / MAX * 100 };
  }));
  // A smooth line through the points, flat out to both edges.
  const line = $derived.by(() => {
    const through = [{ x: 0, y: bands[0].y }, ...bands, { x: 100, y: bands[bands.length - 1].y }];
    return through.slice(1).reduce((path, point, index) => {
      const middle = (through[index].x + point.x) / 2;
      return `${path} C${middle} ${through[index].y} ${middle} ${point.y} ${point.x} ${point.y}`;
    }, `M0 ${through[0].y}`);
  });
</script>

<div class="graph">
  <div class="up-marks" aria-hidden="true">{#each MARKS as at (at)}<span style:bottom="{at / MAX * 100}%">{at}%</span>{/each}</div>
  <div class="plot">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      {#each MARKS as at (at)}
        <line class:plain={at === 100} x1="0" y1={100 - at / MAX * 100} x2="100" y2={100 - at / MAX * 100} />
      {/each}
      {#each bands as band (band.key)}<line x1={band.x} y1="0" x2={band.x} y2="100" />{/each}
      <path class="fill" d="{line} L100 100 L0 100 Z" />
      <path class="curve" d={line} />
    </svg>
    {#each bands as band (band.key)}
      <div class="band" style:left="{band.x}%" style:width="{100 / BANDS.length}%">
        <input type="range" min="0" max={MAX} step="5" aria-label={`${band.hz} Hz`} bind:value={values[band.key]} />
        <i style:top="{band.y}%"></i>
        <output use:typed style:top="{band.y}%" class:below={band.value > MAX * 0.9}>{band.value}%</output>
      </div>
    {/each}
  </div>
  <div class="across-marks" aria-hidden="true">{#each bands as band (band.key)}<span style:left="{band.x}%">{band.hz} Hz</span>{/each}</div>
</div>

<style>
  .graph { display: grid; flex: 1; grid-template-columns: 46px minmax(0, 1fr); grid-template-rows: minmax(260px, 1fr) auto; min-height: 290px; padding: 24px 6px 0 0; }
  .up-marks, .across-marks { position: relative; color: var(--kmd-muted); font-family: var(--font-numeric); font-size: 11.5px; }
  .up-marks span { position: absolute; right: 9px; transform: translateY(50%); }
  .across-marks { grid-column: 2; height: 18px; margin-top: 8px; }
  .across-marks span { position: absolute; transform: translateX(-50%); white-space: nowrap; }
  .plot { position: relative; }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
  line { stroke: color-mix(in srgb, var(--kmd-ink) 7%, transparent); stroke-width: 1; vector-effect: non-scaling-stroke; }
  line.plain { stroke: color-mix(in srgb, var(--kmd-ink) 32%, transparent); stroke-dasharray: 5 5; }
  .fill { fill: color-mix(in srgb, var(--kmd-glow) 16%, transparent); }
  .curve { fill: none; stroke: var(--kmd-accent); stroke-width: 3; vector-effect: non-scaling-stroke; }
  .band { position: absolute; top: 0; bottom: 0; transform: translateX(-50%); }
  /* The whole column is the slider: drag anywhere in it. */
  input[type="range"] { position: absolute; inset: 0; width: 100%; height: 100%; min-width: 0; margin: 0; padding: 0; writing-mode: vertical-lr; direction: rtl; opacity: 0; cursor: ns-resize; }
  i { position: absolute; left: 50%; width: 18px; height: 18px; border: 3px solid var(--kmd-accent); border-radius: 50%; background: #fff; box-shadow: 0 0 12px color-mix(in srgb, var(--kmd-glow) 80%, transparent); transform: translate(-50%, -50%); pointer-events: none; }
  .band:hover i, input:focus-visible + i { outline: 5px solid color-mix(in srgb, var(--kmd-glow) 28%, transparent); }
  output { position: absolute; left: 50%; margin-top: -31px; transform: translateX(-50%); color: var(--kmd-text); font-family: var(--font-numeric); font-size: 12px; font-weight: 700; white-space: nowrap; }
  output.below { margin-top: 14px; }
</style>
