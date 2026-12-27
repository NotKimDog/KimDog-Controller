<script lang="ts">
  // What the game asks for (across) against what the motor gives (up).
  let { values = $bindable() }: { values: Record<string, number> } = $props();

  const SHAPES: [string, number[]][] = [
    ["Linear", [20, 40, 60, 80, 100]],
    ["S Curve", [8, 28, 72, 92, 100]],
    ["Soft Centre", [8, 18, 35, 60, 100]],
    ["Strong Centre", [40, 65, 82, 92, 100]],
  ];
  const MARKS = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
  const points = $derived([1, 2, 3, 4, 5].map((n) => ({
    n, x: n === 5 ? 100 : values[`ffbCurveX${n}`], y: values[`ffbCurveY${n}`],
  })));
  const line = $derived(["0,100", ...points.map((point) => `${point.x},${100 - point.y}`)].join(" "));
  const matches = (ys: number[]) => ys.every((y, index) =>
    values[`ffbCurveY${index + 1}`] === y && (index === 4 || values[`ffbCurveX${index + 1}`] === (index + 1) * 20));
  // A small drawing of each shape for its button.
  const icon = (ys: number[]) => ["0,20", ...ys.map((y, index) => `${(index + 1) * 4},${20 - y / 5}`)].join(" ");

  let plot: HTMLDivElement;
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
    const box = plot.getBoundingClientRect();
    move(dragging, (event.clientX - box.left) / box.width * 100, 100 - (event.clientY - box.top) / box.height * 100);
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
  {#each SHAPES as [name, ys] (name)}
    <button aria-pressed={matches(ys)} onclick={() => shape(ys)}>
      <svg viewBox="-1 -1 22 22" aria-hidden="true"><polyline points={icon(ys)} /></svg>{name}
    </button>
  {/each}
</div>

<div class="graph">
  <span class="axis-name up">Base Output (%)</span>
  <div class="up-marks" aria-hidden="true">{#each MARKS as at (at)}<span style:bottom="{at}%">{at}</span>{/each}</div>
  <div class="plot" bind:this={plot} role="group" aria-label="Force Feedback Curve"
    onpointermove={drag} onpointerup={() => dragging = 0} onpointercancel={() => dragging = 0}>
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      {#each MARKS as at (at)}
        <line x1={at} y1="0" x2={at} y2="100" /><line x1="0" y1={at} x2="100" y2={at} />
      {/each}
      <path class="guide" d="M0 100 L100 0" />
      <polygon points="{line} 100,100" />
      <polyline points={line} />
    </svg>
    <!-- No force in gives no force out, so this end does not move. -->
    <i class="dot fixed" style:left="0%" style:top="100%"></i>
    {#each points as point (point.n)}
      <div class="dot" class:held={dragging === point.n} style:left="{point.x}%" style:top="{100 - point.y}%" tabindex="0" role="slider"
        aria-label={`Point ${point.n}: input ${point.x}%`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={point.y}
        onpointerdown={(event) => { event.preventDefault(); dragging = point.n; plot.setPointerCapture(event.pointerId); }}
        onkeydown={(event) => key(event, point.n, point.x, point.y)}>
        <span class:below={point.y > 90} class:before={point.x > 90}>{point.y}%</span>
      </div>
    {/each}
  </div>
  <div class="across-marks" aria-hidden="true">{#each MARKS as at (at)}<span style:left="{at}%">{at}</span>{/each}</div>
  <span class="axis-name across">Game Force (%)</span>
</div>

<style>
  .shapes { display: flex; flex-wrap: wrap; gap: 8px; margin: 4px 0 14px; }
  .shapes button { display: flex; align-items: center; gap: 8px; padding: 7px 14px; font-size: 12.5px; }
  .shapes button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .shapes svg { width: 18px; height: 18px; }
  .shapes polyline { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .graph { display: grid; flex: 1; grid-template-columns: auto 30px minmax(0, 1fr); grid-template-rows: minmax(300px, 1fr) auto auto; min-height: 340px; padding: 10px 14px 0 0; }
  .axis-name { color: var(--kmd-muted); font-size: 11.5px; font-weight: 700; }
  .up { align-self: center; writing-mode: vertical-rl; transform: rotate(180deg); }
  .across { grid-column: 3; justify-self: center; margin-top: 4px; }
  .up-marks, .across-marks { position: relative; color: var(--kmd-muted); font-family: var(--font-numeric); font-size: 11.5px; }
  .up-marks span { position: absolute; right: 9px; transform: translateY(50%); }
  .across-marks { grid-column: 3; height: 18px; margin-top: 8px; }
  .across-marks span { position: absolute; transform: translateX(-50%); }
  .plot { position: relative; touch-action: none; }
  .plot > svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
  line { stroke: color-mix(in srgb, var(--kmd-ink) 7%, transparent); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .guide { fill: none; stroke: color-mix(in srgb, var(--kmd-ink) 18%, transparent); stroke-dasharray: 5 5; vector-effect: non-scaling-stroke; }
  polygon { fill: color-mix(in srgb, var(--kmd-glow) 16%, transparent); }
  .plot polyline { fill: none; stroke: var(--kmd-accent); stroke-width: 3; stroke-linejoin: round; vector-effect: non-scaling-stroke; }
  .dot { position: absolute; width: 18px; height: 18px; border: 3px solid var(--kmd-accent); border-radius: 50%; background: #fff; box-shadow: 0 0 12px color-mix(in srgb, var(--kmd-glow) 80%, transparent); transform: translate(-50%, -50%); cursor: grab; }
  .dot:hover, .dot:focus-visible, .dot.held { outline: 5px solid color-mix(in srgb, var(--kmd-glow) 28%, transparent); outline-offset: 0; }
  .dot.held { cursor: grabbing; }
  .dot.fixed { width: 14px; height: 14px; border-color: var(--kmd-accent); background: var(--kmd-surface); cursor: default; outline: none; }
  .dot span { position: absolute; bottom: 20px; left: 50%; transform: translateX(-50%); color: var(--kmd-text); font-family: var(--font-numeric); font-size: 12px; font-weight: 700; white-space: nowrap; pointer-events: none; }
  .dot span.below { top: 18px; bottom: auto; }
  .dot span.before { left: auto; right: 14px; transform: none; }
</style>
