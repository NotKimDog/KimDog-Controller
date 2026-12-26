<script lang="ts">
  // What the game asks for (across) against what the motor gives (up).
  let { values = $bindable() }: { values: Record<string, number> } = $props();

  const SHAPES: [string, number[]][] = [
    ["Linear", [20, 40, 60, 80, 100]],
    ["S curve", [8, 28, 72, 92, 100]],
    ["Soft centre", [8, 18, 35, 60, 100]],
    ["Strong centre", [40, 65, 82, 92, 100]],
  ];
  const points = $derived([1, 2, 3, 4, 5].map((n) => ({
    n, x: n === 5 ? 100 : values[`ffbCurveX${n}`], y: values[`ffbCurveY${n}`],
  })));
  const line = $derived(["0,100", ...points.map((point) => `${point.x},${100 - point.y}`)].join(" "));
  const matches = (ys: number[]) => ys.every((y, index) =>
    values[`ffbCurveY${index + 1}`] === y && (index === 4 || values[`ffbCurveX${index + 1}`] === (index + 1) * 20));

  let chart: SVGSVGElement;
  let dragging = $state(0);

  const clamp = (value: number, low: number, high: number) => Math.round(Math.max(low, Math.min(high, value)));

  // Inputs stay in order: each point sits between its neighbours.
  function move(n: number, x: number, y: number) {
    if (n < 5) {
      const low = n === 1 ? 1 : values[`ffbCurveX${n - 1}`] + 1;
      const high = n === 4 ? 99 : values[`ffbCurveX${n + 1}`] - 1;
      values[`ffbCurveX${n}`] = clamp(x, low, high);
    }
    values[`ffbCurveY${n}`] = clamp(y, 0, 100);
  }

  function drag(event: PointerEvent) {
    if (!dragging) return;
    const box = chart.getBoundingClientRect();
    // The drawing has a margin of 4 around the 100 by 100 graph.
    move(dragging, (event.clientX - box.left) / box.width * 108 - 4, 104 - (event.clientY - box.top) / box.height * 108);
  }

  function key(event: KeyboardEvent, n: number, x: number, y: number) {
    const steps: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] };
    const step = steps[event.key];
    if (!step) return;
    event.preventDefault();
    move(n, x + step[0], y + step[1]);
  }

  function shape(ys: number[]) {
    ys.forEach((y, index) => {
      values[`ffbCurveY${index + 1}`] = y;
      if (index < 4) values[`ffbCurveX${index + 1}`] = (index + 1) * 20;
    });
  }
</script>

<div class="shapes">
  {#each SHAPES as [name, ys] (name)}<button aria-pressed={matches(ys)} onclick={() => shape(ys)}>{name}</button>{/each}
</div>
<svg bind:this={chart} viewBox="-4 -4 108 108" role="group" aria-label="Force feedback curve"
  onpointermove={drag} onpointerup={() => dragging = 0} onpointerleave={() => dragging = 0}>
  {#each [0, 25, 50, 75, 100] as at (at)}
    <line x1={at} y1="0" x2={at} y2="100" /><line x1="0" y1={at} x2="100" y2={at} />
  {/each}
  <path class="guide" d="M0 100 L100 0" />
  <polygon points="{line} 100,100" />
  <polyline points={line} />
  {#each points as point (point.n)}
    <circle cx={point.x} cy={100 - point.y} r="2.2" tabindex="0" role="slider"
      aria-label={`Point ${point.n}: input ${point.x}%`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={point.y}
      onpointerdown={(event) => { dragging = point.n; chart.setPointerCapture(event.pointerId); }}
      onkeydown={(event) => key(event, point.n, point.x, point.y)} />
  {/each}
</svg>
<div class="readout">
  {#each points as point (point.n)}<span>{point.x}% → <b>{point.y}%</b></span>{/each}
</div>

<style>
  .shapes { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 10px; }
  .shapes button { padding: 5px 10px; font-size: 12px; }
  .shapes button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  svg { display: block; width: 100%; max-width: 400px; aspect-ratio: 1; margin: 0 auto; touch-action: none; background: color-mix(in srgb, var(--kmd-sink) 28%, transparent); border-radius: 8px; }
  line { stroke: color-mix(in srgb, var(--kmd-ink) 7%, transparent); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .guide { stroke: color-mix(in srgb, var(--kmd-ink) 18%, transparent); stroke-dasharray: 3 3; fill: none; vector-effect: non-scaling-stroke; }
  polygon { fill: color-mix(in srgb, var(--kmd-glow) 14%, transparent); }
  polyline { fill: none; stroke: var(--kmd-accent); stroke-width: 2.5; vector-effect: non-scaling-stroke; }
  circle { fill: #fff; stroke: var(--kmd-accent); stroke-width: 2; vector-effect: non-scaling-stroke; cursor: grab; }
  circle:focus-visible { fill: var(--kmd-accent); outline: none; }
  .readout { display: flex; justify-content: space-between; flex-wrap: wrap; gap: 6px; margin-top: 8px; font-size: 11px; color: var(--kmd-muted); font-family: var(--font-numeric); }
  b { color: var(--kmd-text); }
</style>
