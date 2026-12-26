<script lang="ts">
  let { name, size = 18 }: { name: string; size?: number } = $props();

  const paths: Record<string, string> = {
    overview: "M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z",
    devices: "M4 5h16v11H4zM9 20h6M12 16v4",
    "steering-wheel": "M12 12m-9 0a9 9 0 1 0 18 0a9 9 0 1 0-18 0M12 12m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0M3.5 10h6M14.5 10h6M12 14.5V21",
    wheelbase: "M3 7h18v10H3zM12 12m-3 0a3 3 0 1 0 6 0a3 3 0 1 0-6 0",
    pedals: "M5 7h3v11H5zM11 4h3v14h-3zM17 9h3v9h-3zM3 21h18",
    shifter: "M12 8v7M12 6m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0M7 15h10v6H7z",
    handbrake: "M9 16L15 4M14 3l3 1.5M5 16h14v5H5z",
    stalks: "M12 12m-4 0a4 4 0 1 0 8 0a4 4 0 1 0-8 0M8 11L3 9M16 11l5-2M8 14l-4 3",
    mapping: "M4 6h16v12H4zM7 10h1M11 10h1M15 10h2M8 14h8",
    profiles: "M5 4h11l3 3v13H5zM8 4v5h7V4M8 14h8M8 17h5",
    "led-studio": "M12 12m-9 0a9 9 0 1 0 18 0a9 9 0 1 0-18 0M12 3v6M5 17l5-3M19 17l-5-3M12 12m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0",
    ambient: "M12 12m-4 0a4 4 0 1 0 8 0a4 4 0 1 0-8 0M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2",
    games: "M7 8h10a5 5 0 0 1 5 5v2a3 3 0 0 1-5.5 1.6L15 15H9l-1.5 1.6A3 3 0 0 1 2 15v-2a5 5 0 0 1 5-5zM7 11v3M5.5 12.5h3M16 12h.1M18 13.5h.1",
    "game-telemetry": "M3 12h4l3-8 4 16 3-8h4",
    debug: "M8 9h8v7a4 4 0 0 1-8 0zM9 9a3 3 0 0 1 6 0M4 8l4 3M20 8l-4 3M3 15h5M16 15h5",
    settings: "M4 7h9M17 7h3M15 5v4M4 17h3M11 17h9M9 15v4",
    collapse: "M15 5l-7 7 7 7",
    expand: "M9 5l7 7-7 7",
    refresh: "M20 11a8 8 0 1 0-2.3 6M20 5v6h-6",
    pencil: "M4 20l1-5L16 4a2.1 2.1 0 0 1 3 0l1 1a2.1 2.1 0 0 1 0 3L9 19zM14 6l4 4",
    trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
    power: "M12 3v9M6.3 7a8 8 0 1 0 11.4 0",
    minimise: "M5 19h14M12 4v11M8 11l4 4 4-4",
    tray: "M3 13h5l1.5 3h5l1.5-3h5M5 5h14l2 8v6H3v-6z",
    close: "M6 6l12 12M18 6L6 18",
    sidebar: "M4 4h16v16H4zM9 4v16",
    density: "M4 6h16M4 10h16M4 14h16M4 18h16",
    bolt: "M13 2L4 14h7l-1 8 9-12h-7z",
    "eye-off": "M4 4l16 16M10 5.2A10 10 0 0 1 22 12a14 14 0 0 1-2.5 3.3M6.5 6.8A14 14 0 0 0 2 12a10 10 0 0 0 14 5.5M10 10a3 3 0 0 0 4 4",
    plug: "M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4",
    chat: "M4 5h16v11H10l-5 4v-4H4zM9 10.5h.1M12 10.5h.1M15 10.5h.1",
    cloud: "M7 18a4.5 4.5 0 0 1-.6-9A6 6 0 0 1 18 10a4 4 0 0 1-.5 8z",
    backup: "M4 7c0-4 16-4 16 0s-16 4-16 0v10c0 4 16 4 16 0V7M4 12c0 4 16 4 16 0",
    wrench: "M15 4a5 5 0 0 0-4.6 6.9L4 17.3 6.7 20l6.4-6.4A5 5 0 0 0 20 9l-3 3-3-1-1-3 3-3a5 5 0 0 0-1-1z",
    info: "M12 12m-9 0a9 9 0 1 0 18 0a9 9 0 1 0-18 0M12 11v5M12 8h.1",
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
  stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name] ?? paths.overview} />
</svg>
