<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  type Settings = { enabled: boolean; lane_change: boolean; lane_change_seconds: number; quick_return_seconds: number; device: string | null; keys: Record<string,string> };
  type View = { settings: Settings; actions: { id: string; label: string; buttons: string; default_key: string }[]; status: string; device_name: string | null; devices: { id: string; name: string }[] };
  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let error = $state("");
  let feedback = $state("");
  let busy = $state(false);

  onMount(() => {
    void refresh();
    const timer = window.setInterval(refresh, 900);
    return () => window.clearInterval(timer);
  });
  async function refresh() {
    try { view = await invoke<View>("get_stalks"); draft ??= view.settings; }
    catch (reason) { error = String(reason); }
  }
  async function save(reset = false) {
    if (!draft || busy) return;
    error = ""; feedback = ""; busy = true;
    try {
      if (reset) {
        if (!window.confirm("Restore MOZA stalk keys and timing defaults?")) return;
        await invoke("reset_stalks"); draft = null;
      } else { await invoke("save_stalks", {settings: $state.snapshot(draft)}); }
      await refresh();
      feedback = "Saved indicator-stalks.ini.";
    } catch (reason) { error = String(reason); }
    finally { busy = false; }
  }
</script>

<div class="page">
  <header><h1>Indicator Stalks</h1><p>MOZA multi-function stalk controls for ATS and ETS2.</p></header>
  {#if view && draft}
    <form onsubmit={(event) => { event.preventDefault(); void save(); }}>
      <div class="status"><strong>{view.device_name ?? "No stalk selected"}</strong><span>{view.status}</span></div>
      <section class="card">
        <h2>Assistance</h2>
        <label><input type="checkbox" bind:checked={draft.enabled} /> Use indicator stalk assistance</label>
        <label>Controller
          <select value={draft.device ?? ""} onchange={(event) => { if(draft) draft.device = event.currentTarget.value || null; }}>
            <option value="">Automatically select MOZA stalks</option>
            {#if draft.device && !view.devices.some((device) => device.id === draft?.device)}
              <option value={draft.device}>Saved controller (disconnected)</option>
            {/if}
            {#each view.devices as device (device.id)}<option value={device.id}>{device.name}</option>{/each}
          </select>
        </label>
        <p>Keyboard output must be enabled in Button mapping. Saved button mappings take priority over stalk defaults.</p>
      </section>
      <section class="card">
        <h2>Lane-change tap</h2>
        <label><input type="checkbox" bind:checked={draft.lane_change} /> Keep flashing after a quick return to centre</label>
        <div class="timing">
          <label>Total flash time <input type="number" min="1" max="10" step=".1" required bind:value={draft.lane_change_seconds} /> s</label>
          <label>Quick return threshold <input type="number" min=".1" max="2" step=".05" required bind:value={draft.quick_return_seconds} /> s</label>
        </div>
        <p>Centre is button 9. Return to centre within the quick-return threshold to use the lane-change timer.</p>
      </section>
      <section class="card">
        <h2>Game keys</h2>
        <div class="keys">
          {#each view.actions as action (action.id)}
            <label><span>{action.label}<small>Button {action.buttons}</small></span>
              <input required maxlength="32" bind:value={draft.keys[action.id]} placeholder={action.default_key}
                onkeydown={(event) => {
                  if (event.key === "Tab" || event.key === "Escape" || !draft) return;
                  event.preventDefault();
                  draft.keys[action.id] = event.code;
                }} /></label>
          {/each}
        </div>
      </section>
      <footer><button type="button" onclick={() => save(true)} disabled={busy}>Restore MOZA defaults</button><button class="primary" disabled={busy}>Save stalk settings</button></footer>
    </form>
  {/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if feedback}<p role="status">{feedback}</p>{/if}
</div>

<style>
  .page{padding:28px 32px 48px;max-width:1000px}
  header{margin-bottom:18px} h1{font-size:26px} h2{font-size:17px} p,small,.status span{color:var(--kmd-muted)}
  p{margin-top:5px} form{display:grid;gap:12px}
  .card,.status{border:1px solid var(--kmd-stroke);border-radius:var(--radius);background:var(--kmd-surface);padding:14px 16px}
  .card{display:grid;gap:12px}.status,.timing,footer{display:flex;flex-wrap:wrap;gap:12px;justify-content:space-between}
  .timing{justify-content:start}.keys{display:grid;grid-template-columns:repeat(auto-fit,minmax(235px,1fr));gap:12px 18px}
  label{display:flex;align-items:center;gap:8px}.keys label{justify-content:space-between}.keys small{display:block}
  input,select,button{accent-color:var(--kmd-accent)}
  input:not([type=checkbox]),select,button{padding:7px 9px;border:1px solid var(--kmd-stroke);border-radius:7px;background:var(--kmd-raised);color:var(--kmd-text)}
  input{max-width:95px} select{max-width:400px}.primary{background:var(--kmd-accent);color:var(--kmd-canvas);font-weight:600}
  .error{color:var(--kmd-warning)}
</style>
