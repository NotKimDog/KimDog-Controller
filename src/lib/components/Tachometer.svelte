<script lang="ts">
  let { rpm, maxRpm, gear, speed, unit }: {
    rpm: number | null; maxRpm: number | null; gear: number | null; speed: number | null; unit: string;
  } = $props();

  // A 270 degree dial that opens at the bottom.
  const radius = 118;
  const sweep = 270;
  const start = 135;
  const point = (share: number, r: number) => {
    const angle = (start + share * sweep) * Math.PI / 180;
    return `${150 + Math.cos(angle) * r},${150 + Math.sin(angle) * r}`;
  };
  const arc = (from: number, to: number, r = radius) =>
    `M${point(from, r)}A${r},${r} 0 ${(to - from) * sweep > 180 ? 1 : 0} 1 ${point(to, r)}`;
  const ticks = Array.from({ length: 41 }, (_, index) => index / 40);

  const share = $derived(rpm != null && maxRpm ? Math.min(1, Math.max(0, rpm / maxRpm)) : 0);
  const redline = $derived(share >= 0.9);
</script>

<div class="dial" class:redline role="meter" aria-label="Engine Revs" aria-valuemin={0} aria-valuemax={maxRpm ?? 100}
  aria-valuenow={rpm ?? 0} aria-valuetext={rpm == null ? "No Live Reading" : `${rpm} RPM`}>
  <svg viewBox="0 0 300 262" aria-hidden="true">
    <defs>
      <linearGradient id="revs" gradientUnits="userSpaceOnUse" x1="30" y1="230" x2="270" y2="60">
        <stop offset="0" stop-color="#34e29b" />
        <stop offset="0.55" stop-color="#ffc04d" />
        <stop offset="1" stop-color="#ff3d57" />
      </linearGradient>
    </defs>
    <path class="track" d={arc(0, 1)} />
    <path class="zone" d={arc(0.9, 1, radius + 15)} />
    {#each ticks as tick}
      <path class="tick" class:major={Math.round(tick * 40) % 5 === 0} class:lit={share > 0 && tick <= share}
        d="M{point(tick, radius - 15)}L{point(tick, radius - (Math.round(tick * 40) % 5 === 0 ? 28 : 22))}" />
    {/each}
    {#if share > 0}<path class="value" d={arc(0, share)} />{/if}
  </svg>
  <div class="centre">
    <span class="gear">{gear === -1 ? "R" : gear === 0 ? "N" : gear ?? "–"}</span>
    <span class="speed">{speed == null ? "—" : Math.round(speed)}<small>{unit}</small></span>
  </div>
  <div class="rpm">{rpm == null ? "—" : rpm.toLocaleString()}<small>RPM</small></div>
</div>

<style>
  .dial { position: relative; width: 300px; max-width: 100%; aspect-ratio: 300 / 262; flex-shrink: 0; }
  svg { display: block; width: 100%; height: 100%; overflow: visible; }
  path { fill: none; }
  .track { stroke: color-mix(in srgb, var(--kmd-ink) 7%, transparent); stroke-width: 14; stroke-linecap: round; }
  .zone { stroke: var(--kmd-danger); stroke-width: 3; opacity: 0.8; }
  .tick { stroke: color-mix(in srgb, var(--kmd-ink) 16%, transparent); stroke-width: 1.5; }
  .tick.major { stroke: color-mix(in srgb, var(--kmd-ink) 42%, transparent); stroke-width: 2.5; }
  .tick.lit { stroke: var(--kmd-text); }
  .value { stroke: url(#revs); stroke-width: 14; stroke-linecap: round; filter: drop-shadow(0 0 9px color-mix(in srgb, var(--kmd-glow) 65%, transparent)); }
  .redline .value { stroke: var(--kmd-danger); }
  .centre { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; font-family: var(--font-numeric); font-variant-numeric: tabular-nums; }
  .gear { font-size: 82px; font-weight: 700; line-height: 1; }
  .redline .gear { color: var(--kmd-danger); }
  .speed { font-size: 28px; font-weight: 600; line-height: 1.2; }
  small { font-family: var(--font); font-size: 11px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase; color: var(--kmd-muted); margin-inline-start: 6px; }
  .rpm { position: absolute; bottom: 4px; left: 0; right: 0; text-align: center; font-family: var(--font-numeric); font-size: 17px; font-variant-numeric: tabular-nums; }
</style>
