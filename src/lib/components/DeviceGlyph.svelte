<script lang="ts">
  // Line drawings of the gear, drawn for this app.
  let { kind, size = 40 }: { kind: string; size?: number } = $props();

  const paths: Record<string, string> = {
    // A direct drive base: cooled body, face plate, quick release.
    wheelbase: "M16 8h32a3 3 0 0 1 3 3v43a3 3 0 0 1-3 3H16a3 3 0 0 1-3-3V11a3 3 0 0 1 3-3zM13 17h38M19 8V5h26v3M20 12.500h24M32 23a14 14 0 1 0 0 28 14 14 0 0 0 0-28zM32 30a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM32 25.500v2M32 46.500v2M20.500 37h2M41.500 37h2",
    // A formula rim: grips, screen, rev lights, buttons and dials.
    wheel: "M17 15h30c8 0 13 7 13 17s-3 17-8 17c-5 0-5-7-10-7H22c-5 0-5 7-10 7-5 0-8-7-8-17s5-17 13-17zM13 23c-3 1-4 5-4 9s1 8 3 9c2 0 3-3 3-9s0-9-2-9zM51 23c3 1 4 5 4 9s-1 8-3 9c-2 0-3-3-3-9s0-9 2-9zM24 20h16v11H24zM24 24h16M20 34h.1M20 39h.1M44 34h.1M44 39h.1M27 36a2 2 0 1 0 .1 0zM37 36a2 2 0 1 0 .1 0zM28 17.500h.1M32 17.500h.1M36 17.500h.1M19 20h.1M45 20h.1",
    // Clutch, brake and throttle standing on their plate.
    pedals: "M6 50h52v7H6zM9 10h13v18H9zM26 10h13v18H26zM45 7h9l1 29H44zM15.500 28v22M32.500 28v22M49.500 36v14M13 14.500h.1M18 14.500h.1M13 19h.1M18 19h.1M13 23.500h.1M18 23.500h.1M30 14.500h.1M35 14.500h.1M30 19h.1M35 19h.1M30 23.500h.1M35 23.500h.1",
    // A sequential shifter on its mount.
    shifter: "M30 6h6v13h-6zM33 19v22M27 41h12l3 6H24zM14 47h38v10H14zM21 52h.1M45 52h.1M33 52a2.500 2.500 0 1 0 .1 0z",
    handbrake: "M19 6h8v19h-8zM23 25l5 22M20 47h16l4-6h6a8 8 0 0 1 8 8v8H20zM46 49h.1M28 52h8",
    stalks: "M26 22h12v24H26zM26 29L6 21v-6l20 7M38 29l20-8v-6l-20 7M32 46v11M26 57h12M10 17v5M54 17v5",
    other: "M14 16h36v30H14zM22 25h20M22 34h12M32 46v9M22 55h20M44 37h.1",
  };
</script>

<svg width={size} height={size} viewBox="0 0 64 64" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[kind] ?? paths.other} />
</svg>
