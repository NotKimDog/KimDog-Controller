<script lang="ts">
  import { ordered } from "../favourites.svelte";
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import DeviceStage from "../components/DeviceStage.svelte";
  type Settings = { enabled: boolean; lane_change: boolean; lane_change_seconds: number; quick_return_seconds: number; device: string | null; keys: Record<string,string> };
  type View = { settings: Settings; actions: { id: string; label: string; buttons: string; default_key: string }[]; status: string; device_name: string | null; devices: { id: string; name: string }[] };
  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let error = $state("");
  let feedback = $state("");
  let busy = $state(false);
  let held = $state<number[]>([]);

  /** Whether one of the buttons in "10" or "5–6" is held. */
  function active(buttons: string) {
    const [first, last = first] = buttons.split(/[–-]/).map(Number);
    return held.some((button) => button >= first && button <= last);
  }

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

<div class="page wide">
  <header><h1>Indicator Stalks</h1><p>MOZA multi-function stalk controls for ATS and ETS2.</p></header>
  {#if view && draft}
    <div class="layout">
      <section class="card stage">
        <div class="status"><strong>{view.device_name ?? "No stalk selected"}</strong><span>{view.status}</span></div>
        <DeviceStage kind="stalks" name="MOZA Multi-function Stalks" bind:held />
      </section>

      <form onsubmit={(event) => { event.preventDefault(); void save(); }}>
        <section class="card">
          <h2>Assistance</h2>
          <label class="toggle"><span>Use indicator stalk assistance</span><input type="checkbox" bind:checked={draft.enabled} /></label>
          <label class="toggle"><span>Controller</span>
            <select value={draft.device ?? ""} onchange={(event) => { if(draft) draft.device = event.currentTarget.value || null; }}>
              <option value="">Automatically select MOZA stalks</option>
              {#if draft.device && !view.devices.some((device) => device.id === draft?.device)}
                <option value={draft.device}>Saved controller (disconnected)</option>
              {/if}
              {#each ordered("devices", view.devices, (device) => device.name) as device (device.id)}<option value={device.id}>{device.name}</option>{/each}
            </select>
          </label>
          <p>Keyboard output must be enabled in Button mapping. Saved button mappings take priority over stalk defaults.</p>
        </section>
        <section class="card">
          <h2>Lane-change tap</h2>
          <label class="toggle"><span>Keep flashing after a quick return to centre</span><input type="checkbox" bind:checked={draft.lane_change} /></label>
          <label class="toggle"><span>Total flash time</span><span class="seconds"><input type="number" min="1" max="10" step=".1" required bind:value={draft.lane_change_seconds} /> s</span></label>
          <label class="toggle"><span>Quick return threshold</span><span class="seconds"><input type="number" min=".1" max="2" step=".05" required bind:value={draft.quick_return_seconds} /> s</span></label>
          <p>Centre is button 9. Return to centre within the quick-return threshold to use the lane-change timer.</p>
        </section>
        <section class="card">
          <h2>Game keys</h2>
          <div class="keys">
            {#each view.actions as action (action.id)}
              <label class:active={active(action.buttons)}><span>{action.label}<small>Button {action.buttons}</small></span>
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
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if feedback}<p role="status">{feedback}</p>{/if}
</div>

<style>
  header { margin-bottom: 18px; }
  p, small, .status span { color: var(--kmd-muted); }
  p { margin-top: 5px; }
  .layout { display: grid; grid-template-columns: minmax(0, 7fr) minmax(340px, 5fr); gap: 14px; align-items: start; }
  .stage { position: sticky; top: 16px; display: grid; gap: 12px; }
  form, .card { display: grid; gap: 12px; }
  .layout .card { margin: 0; }
  .status, footer { display: flex; flex-wrap: wrap; gap: 12px; justify-content: space-between; }
  .keys { display: grid; grid-template-columns: repeat(auto-fit, minmax(230px, 1fr)); gap: 8px 16px; }
  label { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .seconds { display: flex; align-items: center; gap: 8px; }
  .keys label { padding: 4px 8px; border: 1px solid transparent; border-radius: 8px; }
  .keys label.active { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 14%, transparent); }
  .keys small { display: block; }
  input:not([type="checkbox"]) { width: 105px; }
  select { max-width: 320px; }
  .error { color: var(--kmd-warning); }
  @media (max-width: 1100px) { .layout { grid-template-columns: 1fr; } .stage { position: static; } }
</style>
