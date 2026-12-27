<script lang="ts">
  // A battery that is green, amber or red by how full it is, and fills from left
  // to right over and over while it charges.
  let { level, charging = false, large = false }: { level: number; charging?: boolean; large?: boolean } = $props();
  const shade = $derived(charging || level > 50 ? "good" : level > 20 ? "middling" : "low");
</script>

<span class="cell {shade}" class:charging class:large aria-hidden="true">
  <i style:--level={`${level}%`}></i>
</span>

<style>
  .cell { position: relative; display: inline-block; flex-shrink: 0; width: 42px; height: 18px; padding: 2px; margin-inline-end: 3px; border: 1.5px solid var(--kmd-stroke-hover); border-radius: 4px; }
  /* The nub on the end. */
  .cell::after { content: ""; position: absolute; top: 4px; bottom: 4px; right: -5px; width: 3px; border-radius: 0 2px 2px 0; background: var(--kmd-stroke-hover); }
  .good { --fill: var(--kmd-live); }
  .middling { --fill: var(--kmd-warning); }
  .low { --fill: var(--kmd-danger); }
  i { display: block; width: var(--level); height: 100%; border-radius: 2px; background: var(--fill); box-shadow: 0 0 8px color-mix(in srgb, var(--fill) 70%, transparent); transition: width 0.6s ease, background-color 0.6s ease; animation: fill-in 0.9s cubic-bezier(0.2, 0.7, 0.2, 1) backwards; }
  @keyframes fill-in { from { width: 0; } }
  .low i { animation: fill-in 0.9s backwards, warn 1.4s ease-in-out 0.9s infinite; }
  @keyframes warn { 50% { opacity: 0.35; } }
  .charging i { animation: charge 1.6s ease-in-out infinite; }
  @keyframes charge { 0% { width: 0; } 75%, 90% { width: 100%; opacity: 1; } 100% { width: 100%; opacity: 0; } }
  .large { display: block; box-sizing: border-box; width: calc(100% - 7px); height: 34px; margin: 0 0 14px; padding: 3px; border-radius: 7px; }
  .large::after { top: 10px; bottom: 10px; right: -7px; width: 5px; }
  .large i { border-radius: 4px; }
</style>
