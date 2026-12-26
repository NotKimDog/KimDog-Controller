<script module lang="ts">
  export type ShutdownProgress = {
    settings: boolean; lighting: boolean; ambient: boolean; input: boolean; base: boolean; finished: boolean;
  };
</script>

<script lang="ts">
  // The boot screen in reverse: each line ticks when that part really has let go.
  // Only transforms and opacity are animated.
  let { progress }: { progress: ShutdownProgress } = $props();

  const STEPS = [
    ["settings", "Saving your presets"],
    ["lighting", "Releasing wheel lighting"],
    ["ambient", "Stopping ambient lighting"],
    ["input", "Releasing your controls"],
    ["base", "Releasing the wheel base"],
  ] as const;

  const done = $derived(STEPS.filter(([key]) => progress[key]).length);
  const late = $derived(progress.finished && done < STEPS.length);
  const headline = $derived(
    late ? "Some of your gear didn't answer in time" : progress.finished ? "All released. See you next race." : "Letting go of your gear…",
  );
</script>

<div class="shutdown">
  <div class="aura" aria-hidden="true"></div>
  <div class="frame">
    <div class="emblem" class:finished={progress.finished}>
      <span class="ring"></span>
      <img src="/kimdog.png" alt="" />
    </div>
    <h1>Shutting down</h1>
    <p class="headline" class:late role="status">{headline}</p>
    <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax={STEPS.length} aria-valuenow={done}>
      <i style:transform="scaleX({done / STEPS.length})"></i>
    </div>
    <ol>
      {#each STEPS as [key, label] (key)}
        {@const status = progress[key] ? "ready" : progress.finished ? "late" : "running"}
        <li class={status}>
          <span class="mark" aria-hidden="true">{status === "ready" ? "✓" : status === "late" ? "!" : ""}</span>
          <strong>{label}</strong>
          <span class="state">{status === "ready" ? "Done" : status === "late" ? "No answer" : "Working"}</span>
        </li>
      {/each}
    </ol>
  </div>
</div>

<style>
  .shutdown { position: relative; height: 100%; overflow: auto; display: grid; place-items: center; padding: 18px; background: var(--kmd-canvas); }
  .aura { position: absolute; inset: 0; pointer-events: none; background: radial-gradient(640px 500px at 50% 30%, color-mix(in srgb, var(--kmd-glow) 20%, transparent), transparent 70%); }
  .frame { position: relative; display: grid; justify-items: center; text-align: center; width: min(440px, 100%); animation: rise 0.3s ease both; }

  .emblem { position: relative; width: 140px; height: 140px; display: grid; place-items: center; margin-bottom: 14px; }
  .emblem img { width: 78px; height: 78px; object-fit: contain; filter: drop-shadow(0 0 16px color-mix(in srgb, var(--kmd-glow) 50%, transparent)); }
  .ring { position: absolute; inset: 10px; border-radius: 50%; background: conic-gradient(from 0deg, #e9ddff, var(--kmd-accent) 15%, transparent 65%); -webkit-mask: radial-gradient(farthest-side, transparent calc(100% - 3px), #000 calc(100% - 2px)); mask: radial-gradient(farthest-side, transparent calc(100% - 3px), #000 calc(100% - 2px)); animation: turn 1.1s linear infinite reverse; }
  .finished .ring { animation: none; background: var(--kmd-live); }

  h1 { font-size: 22px; font-weight: 750; margin: 0 0 4px; }
  .headline { font-size: 13px; color: var(--kmd-muted); margin: 0 0 12px; }
  .headline.late { color: var(--kmd-warning); }
  .bar { width: 100%; height: 5px; border-radius: 5px; background: var(--kmd-stroke); overflow: hidden; margin-bottom: 14px; }
  .bar i { display: block; height: 100%; background: linear-gradient(90deg, var(--kmd-accent-3), #c4a5fd); transform-origin: left; transition: transform 0.3s ease; }

  ol { list-style: none; margin: 0; padding: 0; display: grid; gap: 5px; width: 100%; text-align: left; }
  li { display: flex; align-items: center; gap: 12px; padding: 7px 14px; background: var(--panel); border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); }
  li strong { flex: 1; font-size: 13px; }
  .state { font-size: 11px; color: var(--kmd-muted); }
  .mark { flex: none; width: 20px; height: 20px; display: grid; place-items: center; border-radius: 50%; border: 2px solid var(--kmd-stroke); font-size: 11px; font-weight: 800; }
  .running .mark { border-color: color-mix(in srgb, var(--kmd-glow) 25%, transparent); border-top-color: var(--kmd-accent); animation: turn 0.7s linear infinite; }
  .ready .mark { border-color: var(--kmd-live); color: var(--kmd-live); animation: pop 0.3s ease; }
  .late .mark { border-color: var(--kmd-warning); color: var(--kmd-warning); }

  @keyframes turn { to { transform: rotate(360deg); } }
  @keyframes pop { 50% { transform: scale(1.3); } }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
  @media (prefers-reduced-motion: reduce) {
    .frame, .ring, .mark { animation: none !important; }
  }
</style>
