<script lang="ts">
  // Five points at fixed travel, as the hardware stores them. Written on release.
  let { values, live = null, disabled = false, label, onCommit }:
    { values: number[]; live?: number | null; disabled?: boolean; label: string; onCommit: (values: number[]) => void } = $props();

  const SHAPES: [string, number[]][] = [
    ["Linear", [20, 40, 60, 80, 100]],
    ["S curve", [8, 28, 72, 92, 100]],
    ["Gentle start", [6, 14, 28, 52, 100]],
    ["Sharp start", [48, 72, 86, 94, 100]],
  ];
  let points = $derived([...values]);
  let dragging = $state<number | null>(null);
  let chart: SVGSVGElement;

  const line = $derived(["0,100", ...points.map((y, index) => `${(index + 1) * 20},${100 - y}`)].join(" "));
  const matches = (shape: number[]) => shape.every((y, index) => values[index] === y);
  const clamp = (value: number) => Math.round(Math.max(0, Math.min(100, value)));
  const changed = () => points.some((y, index) => y !== values[index]);

  function move(index: number, y: number) {
    points = points.map((old, at) => at === index ? clamp(y) : old);
  }

  function drag(event: PointerEvent) {
    if (dragging === null) return;
    const box = chart.getBoundingClientRect();
    // The drawing has a margin of 4 around the 100 by 100 graph.
    move(dragging, 104 - (event.clientY - box.top) / box.height * 108);
  }

  function release() {
    if (dragging === null) return;
    dragging = null;
    if (changed()) onCommit(points);
  }

  function key(event: KeyboardEvent, index: number) {
    const step = event.key === "ArrowUp" ? 1 : event.key === "ArrowDown" ? -1 : 0;
    if (!step || disabled) return;
    event.preventDefault();
    move(index, points[index] + step);
  }
</script>

<div class="shapes">
  {#each SHAPES as [name, shape] (name)}
    <button type="button" {disabled} aria-pressed={matches(shape)} onclick={() => onCommit(shape)}>
      <svg class="icon" viewBox="0 0 100 100" aria-hidden="true"><polyline points={["0,100", ...shape.map((y, at) => `${(at + 1) * 20},${100 - y}`)].join(" ")} /></svg>
      {name}
    </button>
  {/each}
</div>
<svg class="chart" bind:this={chart} viewBox="-4 -4 108 108" role="group" aria-label={`${label} curve`}
  onpointermove={drag} onpointerup={release} onpointercancel={release}>
  {#each [0, 20, 40, 60, 80, 100] as at (at)}
    <line x1={at} y1="0" x2={at} y2="100" /><line x1="0" y1={at} x2="100" y2={at} />
  {/each}
  <polygon points="{line} 100,100" />
  <polyline points={line} />
  {#if live !== null}<line class="live" x1="0" x2="100" y1={100 - live} y2={100 - live} />{/if}
  {#each points as y, index}
    <circle cx={(index + 1) * 20} cy={100 - y} r="3" tabindex={disabled ? -1 : 0} role="slider"
      aria-label={`${label} at ${(index + 1) * 20}% travel`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={y}
      onpointerdown={(event) => { if (disabled) return; dragging = index; chart.setPointerCapture(event.pointerId); }}
      onkeydown={(event) => key(event, index)} onkeyup={() => { if (dragging === null && changed()) onCommit(points); }} />
  {/each}
</svg>
<div class="readout">
  <!-- Under its own point: the drawing has a margin of 4 around 100. -->
  {#each points as y, index}<span style="left:{((index + 1) * 20 + 4) / 108 * 100}%">{y}%</span>{/each}
</div>
<p class="hint">Drag a point: output at 20 to 100% of travel.</p>

<style>
  .shapes { display: grid; grid-template-columns: repeat(auto-fit, minmax(76px, 1fr)); gap: 6px; }
  .shapes button { display: grid; justify-items: center; gap: 4px; padding: 7px 6px; font-size: 11px; }
  .icon { width: 30px; height: 22px; overflow: visible; }
  .icon polyline { stroke: currentColor; stroke-width: 2; }
  .hint { margin: 0; text-align: center; font-size: 11px; color: var(--kmd-muted); }
  .shapes button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .chart { display: block; width: 100%; max-width: 360px; aspect-ratio: 1; margin: 0 auto; touch-action: none; background: rgba(0, 0, 0, 0.28); border-radius: 8px; }
  line { stroke: rgba(255, 255, 255, 0.07); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .live { stroke: var(--kmd-live); stroke-width: 1.5; }
  polygon { fill: rgba(139, 92, 246, 0.14); }
  polyline { fill: none; stroke: var(--kmd-accent); stroke-width: 2.5; vector-effect: non-scaling-stroke; }
  circle { fill: #fff; stroke: var(--kmd-accent); stroke-width: 2; vector-effect: non-scaling-stroke; cursor: ns-resize; }
  circle:focus-visible { fill: var(--kmd-accent); outline: none; }
  .readout { position: relative; width: 100%; max-width: 360px; height: 16px; margin: 0 auto; font-size: 11px; color: var(--kmd-muted); font-family: var(--font-numeric); }
  .readout span { position: absolute; transform: translateX(-50%); }
</style>
