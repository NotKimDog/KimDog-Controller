<script lang="ts">
  // The hardware stores five heights, at 20 to 100% of the range. The dots can be
  // moved freely: what is sent is the five heights that follow the shape drawn,
  // and the two end dots also set where the range starts and ends.
  let { values, deadzone = 0, min = 0, max = 100, live = null, disabled = false, label, storageKey, onCommit }: {
    values: number[]; deadzone?: number; min?: number; max?: number; live?: number | null; disabled?: boolean; label: string;
    storageKey: string; onCommit: (values: number[], range: [number, number]) => void;
  } = $props();

  type Point = [number, number];
  const FIXED = [20, 40, 60, 80, 100];
  const GAP = 3;
  const SHAPES: [string, number[]][] = [
    ["Linear", [20, 40, 60, 80, 100]],
    ["S Curve", [8, 28, 72, 92, 100]],
    ["Gentle Start", [6, 14, 28, 52, 100]],
    ["Sharp Start", [48, 72, 86, 94, 100]],
  ];
  const clamp = (value: number, low = 0, high = 100) => Math.round(Math.max(low, Math.min(high, value)));
  /** A height between its neighbours, so pressing further never sends less: no peaks or dips. */
  const rising = (index: number, y: number) => clamp(y, points[index - 1]?.[1] ?? 0, points[index + 1]?.[1] ?? 100);
  const onFixed = (ys: number[]): Point[] => ys.map((y, at) => [FIXED[at], y]);

  /** The drawn shape's heights where the hardware wants them. */
  function sample(shape: Point[]) {
    const line: Point[] = [[0, 0], ...shape];
    return FIXED.map((x, at) => {
      if (at === 4) return shape[4][1];
      const next = line.findIndex(([px]) => px >= x);
      const [ax, ay] = line[next - 1], [bx, by] = line[next];
      return clamp(ay + (by - ay) * (x - ax) / (bx - ax));
    });
  }

  /** The shape last drawn, as long as the device still holds what it gave. */
  function remembered(ys: number[]): Point[] {
    try {
      const shape: Point[] = JSON.parse(localStorage.getItem(storageKey) ?? "null");
      if (shape?.length === 5 && sample(shape).every((y, at) => y === ys[at])) return shape;
    } catch { /* The device's own heights stand. */ }
    return onFixed(ys);
  }

  let points = $derived(remembered(values));
  let range = $derived<[number, number]>([min, max]);
  let dragging = $state<number | "start" | null>(null);
  let chart: SVGSVGElement;

  /** Where a point of the shape sits across the pedal's whole travel. */
  const across = (x: number) => range[0] + x * (range[1] - range[0]) / 100;
  const path = (shape: Point[]) => [`0,100`, `${range[0]},100`, ...shape.map(([x, y]) => `${across(x)},${100 - y}`), `100,${100 - shape[4][1]}`].join(" ");
  const sent = $derived(sample(points));
  const matches = (shape: number[]) => shape.every((y, index) => values[index] === y);

  function move(index: number | "start", x: number, y: number) {
    if (index === "start") {
      range = [clamp(x, 0, range[1] - 10), range[1]];
      return;
    }
    // The top dot's sideways place is the end of the range.
    if (index === 4) {
      range = [range[0], clamp(x, range[0] + 10, 100)];
      points = points.map((old, at) => at === 4 ? [100, rising(4, y)] : old);
      return;
    }
    const share = (x - range[0]) / (range[1] - range[0]) * 100;
    const low = (index ? points[index - 1][0] : 0) + GAP;
    const high = points[index + 1][0] - GAP;
    points = points.map((old, at) => at === index ? [clamp(share, low, high), rising(index, y)] : old);
  }

  function commit() {
    localStorage.setItem(storageKey, JSON.stringify(points));
    if (range[0] !== min || range[1] !== max || sent.some((y, index) => y !== values[index])) onCommit(sent, range);
  }

  function drag(event: PointerEvent) {
    if (dragging === null) return;
    const box = chart.getBoundingClientRect();
    // The drawing has a margin of 4 around the 100 by 100 graph.
    move(dragging, (event.clientX - box.left) / box.width * 108 - 4, 104 - (event.clientY - box.top) / box.height * 108);
  }

  function release() {
    if (dragging === null) return;
    dragging = null;
    commit();
  }

  function grab(event: PointerEvent, index: number | "start") {
    if (disabled) return;
    dragging = index;
    chart.setPointerCapture(event.pointerId);
  }

  function key(event: KeyboardEvent, index: number | "start") {
    const [dx, dy] = ({ ArrowUp: [0, 1], ArrowDown: [0, -1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] } as Record<string, Point>)[event.key] ?? [0, 0];
    if ((!dx && !dy) || disabled) return;
    event.preventDefault();
    if (index === "start") move(index, range[0] + dx, 0);
    else move(index, index === 4 ? range[1] + dx : across(points[index][0]) + dx, points[index][1] + dy);
  }

  const released = () => { if (dragging === null) commit(); };

  function pick(shape: number[]) {
    localStorage.removeItem(storageKey);
    points = onFixed(shape);
    onCommit(shape, range);
  }
</script>

<div class="shapes">
  {#each SHAPES as [name, shape] (name)}
    <button type="button" {disabled} aria-pressed={matches(shape)} onclick={() => pick(shape)}>
      <svg class="icon" viewBox="0 0 100 100" aria-hidden="true"><polyline points={["0,100", ...shape.map((y, at) => `${FIXED[at]},${100 - y}`)].join(" ")} /></svg>
      {name}
    </button>
  {/each}
</div>
<svg class="chart" bind:this={chart} viewBox="-4 -4 108 108" role="group" aria-label={`${label} curve`}
  onpointermove={drag} onpointerup={release} onpointercancel={release}>
  {#each [0, 20, 40, 60, 80, 100] as at (at)}
    <line x1={at} y1="0" x2={at} y2="100" /><line x1="0" y1={at} x2="100" y2={at} />
  {/each}
  <polygon points="{path(onFixed(sent))} 100,100" />
  <polyline points={path(onFixed(sent))} />
  <polyline class="drawn" points={path(points)} />
  {#if live !== null}<line class="live" x1="0" x2="100" y1={100 - live} y2={100 - live} />{/if}
  <circle class="start" cx={range[0]} cy="100" r="3" tabindex={disabled ? -1 : 0} role="slider"
    aria-label={`${label} range start`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={range[0]}
    onpointerdown={(event) => grab(event, "start")} onkeydown={(event) => key(event, "start")} onkeyup={released} />
  {#each points as [x, y], index}
    <circle cx={across(x)} cy={100 - y} r="3" tabindex={disabled ? -1 : 0} role="slider"
      aria-label={`${label} point ${index + 1}`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={y}
      onpointerdown={(event) => grab(event, index)} onkeydown={(event) => key(event, index)} onkeyup={released} />
  {/each}
</svg>
<div class="readout">
  <!-- The heights the device holds, at its own five places. -->
  {#each sent as y, index}<span style="left:{(across(FIXED[index]) + 4) / 108 * 100}%">{y}%</span>{/each}
</div>
<p class="hint">Drag any dot. The ends set the range ({Math.max(0, range[0] - deadzone)}% to {range[1]}%){deadzone ? `, after a ${deadzone}% deadzone` : ""}. The solid line is what the device uses.</p>

<style>
  .shapes { display: grid; grid-template-columns: repeat(auto-fit, minmax(76px, 1fr)); gap: 6px; }
  .shapes button { display: grid; justify-items: center; gap: 4px; padding: 7px 6px; font-size: 11px; }
  .icon { width: 30px; height: 22px; overflow: visible; }
  .icon polyline { stroke: currentColor; stroke-width: 2; }
  .hint { margin: 0; text-align: center; font-size: 11px; color: var(--kmd-muted); }
  .shapes button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .chart { display: block; width: 100%; max-width: 360px; aspect-ratio: 1; margin: 0 auto; touch-action: none; background: color-mix(in srgb, var(--kmd-sink) 28%, transparent); border-radius: 8px; }
  line { stroke: color-mix(in srgb, var(--kmd-ink) 7%, transparent); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .live { stroke: var(--kmd-live); stroke-width: 1.5; }
  polygon { fill: color-mix(in srgb, var(--kmd-glow) 14%, transparent); }
  polyline { fill: none; stroke: var(--kmd-accent); stroke-width: 2.5; vector-effect: non-scaling-stroke; }
  polyline.drawn { stroke: var(--kmd-ink); stroke-width: 1; stroke-dasharray: 3 4; opacity: 0.55; }
  circle { fill: #fff; stroke: var(--kmd-accent); stroke-width: 2; vector-effect: non-scaling-stroke; cursor: move; }
  circle.start { cursor: ew-resize; }
  circle:focus-visible { fill: var(--kmd-accent); outline: none; }
  .readout { position: relative; width: 100%; max-width: 360px; height: 16px; margin: 0 auto; font-size: 11px; color: var(--kmd-muted); font-family: var(--font-numeric); }
  .readout span { position: absolute; transform: translateX(-50%); }
</style>
