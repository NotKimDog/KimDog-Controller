<script lang="ts">
  import RgbPanel from "../components/RgbPanel.svelte";
  let { hardwareAvailable }: { hardwareAvailable: boolean } = $props();
</script>

<div class="page">
  <header><h1>Ambient RGB</h1><p>Standby, startup and telemetry lighting for room strips.</p></header>
  <RgbPanel ambient={true} {hardwareAvailable} />
</div>

<style>
  .page {padding:28px 32px 48px;max-width:1100px}
  h1 {font-size:24px;font-weight:650}
  p {color:var(--kmd-muted);margin-top:4px}
</style>
