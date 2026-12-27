<script module lang="ts">
  export type RoomLight = { id: string; name: string; connected: boolean; enabled: boolean; server: boolean };
</script>

<script lang="ts">
  // The room's Bluetooth lights, whether this PC or the bridge server holds them.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { repeat } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";

  let { onBack, onNavigate }: { onBack: () => void; onNavigate: (page: string) => void } = $props();

  let lights = $state<RoomLight[]>([]);
  let busy = $state("");
  let problem = $state("");
  const server = $derived(lights.some((light) => light.server));

  async function load() {
    try { lights = await invoke<RoomLight[]>("get_room_lights"); }
    catch (reason) { problem = String(reason); }
  }

  async function run(doing: string, job: () => Promise<void>) {
    if (busy) return;
    busy = doing;
    problem = "";
    try { await job(); await load(); }
    catch (reason) { problem = String(reason); }
    finally { busy = ""; }
  }

  const rename = (light: RoomLight, name: string) => run("Saving…", async () => {
    await invoke("name_room_light", { id: light.id, name });
  });
  const move = (light: RoomLight, earlier: boolean) => run("Saving…", async () => {
    await invoke("move_room_light", { id: light.id, earlier });
  });
  const identify = (light: RoomLight) => run("Flashing…", async () => {
    await invoke("identify_room_light", { id: light.id });
  });
  const use = (light: RoomLight, on: boolean) => run(on ? "Connecting the light…" : "Letting the light go…", async () => {
    await invoke("use_rgb_bridge_light", { id: light.id, on });
  });
  const look = () => run("The server is looking for lights…", async () => {
    await invoke("scan_rgb_bridge");
  });

  onMount(() => {
    void load();
    const timer = repeat(() => { if (!busy) void load(); }, 2000);
    return () => timer?.();
  });
</script>

<header class="bar">
  <div>
    <h1>Room Lights</h1>
    <p>Effects run from the first light to the last, and indicators use each end.</p>
  </div>
  <div class="actions">
    <button onclick={onBack}>← All Devices</button>
    {#if server}<button onclick={look} disabled={!!busy}>Look for Lights</button>{/if}
    <button class="primary" onclick={() => onNavigate("ambient")}>Open Ambient RGB</button>
  </div>
</header>

{#if busy}<p class="note" role="status">{busy}</p>{/if}
{#if problem}<p class="problem" role="alert">{privacy.text(problem)}</p>{/if}

<div class="lights">
  {#each lights as light, index (light.id)}
    <section class="light" class:off={!light.connected}>
      <h2><i class="state-dot {light.connected ? "connected" : "attention"}"></i>Light {index + 1}<small>{light.connected ? "Connected" : light.enabled ? "Waiting for It" : "Not in Use"}</small></h2>
      <label class="name">Name
        <input maxlength="48" value={light.name} onchange={(event) => rename(light, event.currentTarget.value)} />
      </label>
      <dl>
        <div><dt>Connected Through</dt><dd>{light.server ? "Bridge Server" : "This PC’s Bluetooth"}</dd></div>
        <div><dt>Address</dt><dd>{privacy.enabled ? "Hidden" : light.id}</dd></div>
      </dl>
      <div class="actions">
        <button class="primary" onclick={() => identify(light)} disabled={!!busy || !light.connected}>Flash to Identify</button>
        <button onclick={() => move(light, true)} disabled={!!busy || index === 0}>Move Earlier</button>
        <button onclick={() => move(light, false)} disabled={!!busy || index === lights.length - 1}>Move Later</button>
      </div>
      {#if light.server}
        <label class="use">Use This Light <input type="checkbox" checked={light.enabled} disabled={!!busy} onchange={(event) => use(light, event.currentTarget.checked)} /></label>
      {/if}
    </section>
  {:else}
    <p class="note">No lights yet. Turn on “Send to Lights” in Ambient RGB, or set up the bridge server there.</p>
  {/each}
</div>

<style>
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 10px; }
  .bar p, .note, dt, small { color: var(--kmd-muted); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .problem { color: var(--kmd-warning); }
  .lights { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 360px), 1fr)); gap: 10px; align-items: start; }
  .light { display: grid; gap: 14px; padding: 16px; border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); }
  h2 { display: flex; align-items: center; gap: 10px; font-size: 15px; padding-bottom: 10px; border-bottom: 1px solid var(--kmd-stroke); }
  h2 small { margin-inline-start: auto; font-size: 12px; font-weight: 400; }
  .name { display: grid; gap: 6px; }
  .name input { width: 100%; }
  dl { display: grid; gap: 8px; margin: 0; font-size: 13px; }
  dl div { display: flex; justify-content: space-between; gap: 14px; }
  dd { margin: 0; text-align: end; user-select: text; }
  .use { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding-top: 12px; border-top: 1px solid var(--kmd-stroke); }
</style>
