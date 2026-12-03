<script lang="ts">
  let { pageId }: { pageId: string } = $props();

  const titles: Record<string, string> = {
    mapping: "Button mapping",
    profiles: "Profiles",
    "led-studio": "Lighting Studio",
    ambient: "Ambient RGB",
    games: "Game integrations",
    community: "Community",
    settings: "Settings",
  };

  const title = $derived(titles[pageId] ?? pageId);
</script>

<div class="page">
  <header>
    <h1>{title}</h1>
    <p class="sub">This page is scaffolded and ready for implementation.</p>
  </header>

  <div class="card">
    <p>Coming in Early Access builds:</p>
    <ul>
      {#if pageId === "led-studio"}
        <li>Wheel LED zones & effects</li>
        <li>RPM / limiter / flag lighting</li>
        <li>Live preview</li>
      {:else if pageId === "ambient"}
        <li>Room / strip controllers</li>
        <li>Standby effects engine</li>
        <li>Schedules & priorities</li>
      {:else if pageId === "mapping"}
        <li>Input assignment</li>
        <li>Stalks & multi-function controls</li>
        <li>Cloud sync of bindings</li>
      {:else if pageId === "games"}
        <li>Flight Simulator 2020 / 2024</li>
        <li>Telemetry readers</li>
        <li>Supported games list</li>
      {:else}
        <li>Full feature set from the original app</li>
        <li>Improved UX and performance</li>
      {/if}
    </ul>
  </div>
</div>

<style>
  .page {
    padding: 28px 32px 48px;
    max-width: 800px;
  }
  h1 {
    font-size: 24px;
    font-weight: 650;
  }
  .sub {
    color: var(--kmd-muted);
    margin-top: 6px;
    margin-bottom: 24px;
  }
  .card {
    background: var(--kmd-surface);
    border: 1px solid var(--kmd-stroke);
    border-radius: var(--radius);
    padding: 22px 24px;
  }
  ul {
    margin-top: 12px;
    padding-left: 18px;
  }
  li {
    margin: 6px 0;
    color: var(--kmd-muted);
  }
</style>
