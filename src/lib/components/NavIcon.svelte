<script lang="ts">
  // Solid icons for the sidebar, drawn for sim gear. Holes are cut with the even-odd rule.
  let { name, size = 20 }: { name: string; size?: number } = $props();

  const paths: Record<string, string> = {
    overview: "M12 2.6 2.4 10.4a1 1 0 0 0 .63 1.78H4.5V20a1.4 1.4 0 0 0 1.4 1.4h3.6v-6h5v6h3.6a1.4 1.4 0 0 0 1.4-1.4v-7.82h1.47a1 1 0 0 0 .63-1.78z",
    // A steering wheel.
    devices: "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm0 3a7 7 0 0 0-6.7 5h3.4L10 9h4l1.3 1h3.4A7 7 0 0 0 12 5zm-6.9 8.2a7 7 0 0 0 5.4 5.65V15L9 13.2zm13.8 0H15L13.500 15v3.85a7 7 0 0 0 5.4-5.65z",
    // Four tiles, one for each thing plugged in.
    manager: "M3 3h8v8H3zM13 3h8v8h-8zM3 13h8v8H3zM13 13h8v8h-8z",
    // A gamepad.
    games: "M7.5 6h9a6 6 0 0 1 6 6v2.3a3.7 3.7 0 0 1-6.6 2.3L14.700 15H9.3l-1.2 1.6a3.7 3.7 0 0 1-6.6-2.3V12a6 6 0 0 1 6-6zM6.3 8.7v1.8H4.5v2h1.8v1.8h2v-1.8h1.8v-2H8.3V8.7zm9.4 1.1a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4zm2.8 2.1a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4z",
    // A lamp with its glow.
    ambient: "M12 6a6 6 0 0 1 3.5 10.9V18h-7v-1.1A6 6 0 0 1 12 6zM9 19.500h6v1a1.500 1.500 0 0 1-1.500 1.500h-3A1.500 1.500 0 0 1 9 20.500zM11 1.500h2v3h-2zM2 11h3v2H2zm17 0h3v2h-3zM4.2 5.600 5.600 4.2l2.100 2.100-1.400 1.400zm12.100.700 2.100-2.100 1.400 1.400-2.100 2.100z",
    // Three faders.
    profiles: "M5 2.500h2V8h1.500v4h-7V8H5zM3.500 13.500h5V14H7v7.500H5V14H3.500zM11 2.500h2V13h1.500v4h-5v-4H11zM11 18.500h2v3h-2zM17 2.500h2V5h1.500v4h-5V5H17zM17 10.500h2v11h-2z",
    debug: "M9 4.500a3 3 0 0 1 6 0L17 3l1.2 1.500-2.400 2A7 7 0 0 1 17 9H7a7 7 0 0 1 1.200-2.500l-2.400-2L7 3zM7 10.500h4.200V21A5 5 0 0 1 7 16zm5.800 0H17V16a5 5 0 0 1-4.200 5zM2 12h3.500v2H2zm16.500 0H22v2h-3.500z",
    settings: "M10.300 2h3.400l.5 2.700 1.700.7 2.300-1.600 2.400 2.4-1.600 2.3.7 1.700 2.700.5v3.400l-2.700.5-.7 1.700 1.6 2.3-2.4 2.400-2.300-1.600-1.7.7-.5 2.700h-3.400l-.5-2.700-1.700-.7-2.3 1.600-2.4-2.4 1.6-2.3-.7-1.7-2.700-.5v-3.4l2.7-.5.7-1.700-1.600-2.3 2.4-2.4 2.3 1.6 1.7-.7zM12 8.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z",
    collapse: "M14.600 5 16 6.400 10.400 12l5.600 5.600-1.4 1.4-7-7z",
    expand: "M9.400 5 8 6.400l5.600 5.600L8 17.600 9.400 19l7-7z",
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd" aria-hidden="true">
  <path d={paths[name] ?? paths.overview} />
</svg>
