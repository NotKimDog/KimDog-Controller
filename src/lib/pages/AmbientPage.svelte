<script lang="ts">
  import RgbPanel from "../components/RgbPanel.svelte";
  let { hardwareAvailable }: { hardwareAvailable: boolean } = $props();
</script>

<div class="page wide device-page">
  <header><h1>Ambient RGB</h1><p>Standby, startup and telemetry lighting for room strips.</p></header>
  <RgbPanel ambient={true} {hardwareAvailable} />
</div>

<style>
  /* Layout comes from the shared page frame. */
  header { margin-bottom: 10px; }
</style>
