<script lang="ts">
  // Lights on another computer, reached through the KimDog RGB Bridge server.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { repeat } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";

  type Light = { id: string; name: string | null; connected: boolean; enabled: boolean };
  type View = { address: string; configured: boolean; online: boolean; problem: string; lights: Light[] };

  let view = $state<View | null>(null);
  let address = $state("");
  let token = $state("");
  let found = $state("");
  let busy = $state("");
  let problem = $state("");

  async function load() {
    try {
      view = await invoke<View>("get_rgb_bridge");
      address ||= view.address;
    } catch (reason) { problem = String(reason); }
  }

  async function run(doing: string, job: () => Promise<void>) {
    if (busy) return;
    busy = doing;
    problem = "";
    try { await job(); }
    catch (reason) { problem = String(reason); }
    finally { busy = ""; }
  }

  const find = () => run("Looking for your server…", async () => {
    const answer = await invoke<string | null>("find_rgb_bridge");
    found = answer ?? "";
    if (answer) address = answer;
    else problem = "No bridge server answered on your network. Check it is running, or type its address.";
  });
  const connect = () => run("Connecting…", async () => {
    view = await invoke<View>("set_rgb_bridge", { address, token });
    address = view.address;
    token = "";
    found = "";
  });
  const forget = () => run("Forgetting…", async () => {
    view = await invoke<View>("set_rgb_bridge", { address: "", token: "" });
    address = token = found = "";
  });
  const scan = () => run("The server is looking for lights…", async () => {
    view = await invoke<View>("scan_rgb_bridge");
  });
  const use = (light: Light, on: boolean) => run(on ? "Connecting the light…" : "Letting the light go…", async () => {
    view = await invoke<View>("use_rgb_bridge_light", { id: light.id, on });
  });

  onMount(() => {
    // Not set up yet: see whether a server is running.
    void load().then(() => { if (view && !view.configured) void find(); });
    const timer = repeat(() => { if (!busy) void load(); }, 2000);
    return () => timer?.();
  });
</script>

<section class="card">
  <h2>Bridge Server
    {#if view?.configured}<em class:on={view.online}>{view.online ? "Connected" : "Not Answering"}</em>{/if}
  </h2>
  <p>For a PC without Bluetooth: another computer running the KimDog RGB Bridge drives the lights.</p>
  {#if found}<p class="found" role="status">Found a server at {privacy.text(found)}. Paste its token to connect.</p>{/if}

  <label>Server Address <input bind:value={address} placeholder="192.168.0.70" autocomplete="off" spellcheck="false" /></label>
  <label>Token
    <input type="password" bind:value={token} autocomplete="off" placeholder={view?.configured ? "Saved. Type to replace it." : "From rgb_server.json on the server"} />
  </label>
  <div class="actions">
    <button class="primary" onclick={connect} disabled={!!busy || !address.trim() || (!view?.configured && !token.trim())}>Connect</button>
    <button onclick={find} disabled={!!busy}>Find Server</button>
    {#if view?.configured}<button onclick={forget} disabled={!!busy}>Forget</button>{/if}
  </div>

  {#if busy}<p role="status">{busy}</p>{/if}
  {#if problem || view?.problem}<p class="problem" role="alert">{privacy.text(problem || view?.problem || "")}</p>{/if}

  {#if view?.configured}
    <h3>Lights on the Server</h3>
    {#each view.lights as light (light.id)}
      <label class="light">
        <span><strong>{light.name || "Bluetooth Light"}</strong><small>{light.connected ? "Connected" : light.enabled ? "Waiting for it" : "Not in use"} · {privacy.text(light.id)}</small></span>
        <input type="checkbox" checked={light.enabled} disabled={!!busy || !view.online} onchange={(event) => use(light, event.currentTarget.checked)} />
      </label>
    {:else}
      <p>The server knows of no lights yet.</p>
    {/each}
    <button onclick={scan} disabled={!!busy || !view.online}>Look for Lights</button>
  {/if}
</section>

<style>
  .card { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  h2 { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 15px; padding-bottom: 10px; border-bottom: 1px solid var(--kmd-stroke); }
  h3 { font-size: 13px; padding-top: 12px; border-top: 1px solid var(--kmd-stroke); }
  em { font-style: normal; font-size: 11px; font-weight: 700; padding: 2px 10px; border-radius: 99px; background: var(--kmd-warning-subtle); color: var(--kmd-warning); }
  em.on { background: var(--kmd-live-subtle); color: var(--kmd-live); }
  p { color: var(--kmd-muted); font-size: 12.5px; }
  .found { color: var(--kmd-live); }
  .problem { color: var(--kmd-warning); }
  label { display: grid; gap: 6px; }
  label input:not([type="checkbox"]) { width: 100%; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .card > button { align-self: flex-start; }
  .light { display: flex; align-items: center; justify-content: space-between; gap: 14px; }
  .light span { display: grid; gap: 2px; min-width: 0; }
  .light small { color: var(--kmd-muted); font-size: 12px; }
</style>
