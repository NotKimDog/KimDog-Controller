<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import RgbPanel from "../components/RgbPanel.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Zone = {
    id: string;
    name: string;
    index_start: number;
    index_end: number;
    colour: string;
    effect: string;
  };

  type LightingStatus = {
    engine_ready: boolean;
    active_profile: string | null;
    wheel_leds_active: boolean;
    ambient_active: boolean;
    fps: number;
    zones: Zone[];
  };

  type Profile = {
    id: string;
    name: string;
    description: string;
    rpm_enabled: boolean;
    flags_enabled: boolean;
    brightness: number;
  };

  let status = $state<LightingStatus | null>(null);
  let profiles = $state<Profile[]>([]);
  let loading = $state(true);
  let previewColour = $state("#22c55e");
  let message = $state("");
  let renderedColour = $state("");
  let presetName = $state("");
  let savingPreset = $state(false);
  let hardwarePreviewPending = $state(false);
  let wheel = $state<{ wheel_connected: boolean; wheel_preview_active: boolean } | null>(null);

  onMount(() => {
    void load();
    void refreshWheel();
    const interval = window.setInterval(load, 2000);
    const wheelTimer = window.setInterval(refreshWheel, 250);
    return () => {
      window.clearInterval(interval);
      window.clearInterval(wheelTimer);
    };
  });

  async function refreshWheel() {
    try {
      wheel = await invoke("get_rgb", { ambient: false });
    } catch {
      wheel = null;
    }
  }

  async function load() {
    try {
      const [s, p] = await Promise.all([
        invoke<LightingStatus>("get_lighting_status"),
        invoke<Profile[]>("list_lighting_profiles"),
      ]);
      status = s;
      profiles = p;
    } catch (e) {
      message = String(e);
    } finally {
      loading = false;
    }
  }

  async function selectProfile(id: string) {
    try {
      status = await invoke<LightingStatus>("set_active_profile", { profileId: id });
      const name = profiles.find((profile) => profile.id === id)?.name ?? id;
      message = `Manual preset set to ${name}.`;
    } catch (e) {
      message = String(e);
    }
  }

  async function sendPreview(onWheel = false) {
    const hex = previewColour.replace("#", "");
    const r = parseInt(hex.slice(0, 2), 16) || 0;
    const g = parseInt(hex.slice(2, 4), 16) || 0;
    const b = parseInt(hex.slice(4, 6), 16) || 0;
    renderedColour = previewColour;
    if (!onWheel) return;
    hardwarePreviewPending = true;
    try {
      await invoke("set_wheel_colour_preview", { colour: [r, g, b] });
      await refreshWheel();
      message = "";
    } catch (reason) {
      message = String(reason);
    } finally {
      hardwarePreviewPending = false;
    }
  }

  async function stopPreview() {
    try {
      await invoke("set_wheel_colour_preview", { colour: null });
      await refreshWheel();
      message = "";
    } catch (reason) { message = String(reason); }
  }

  async function saveWheelLights(event: SubmitEvent) {
    event.preventDefault();
    if (!presetName.trim() || savingPreset) return;
    savingPreset = true;
    const source = profiles.find((profile) => profile.id === status?.active_profile);
    try {
      await invoke("save_preset", { draft: {
        id: null, name: presetName, notes: "", brightness: source?.brightness ?? 80,
        colour: previewColour, rpmEnabled: source?.rpm_enabled ?? true, flagsEnabled: source?.flags_enabled ?? true,
        games: [], gameDefault: false, mozaId: null, category: "steering_wheel",
      } });
      presetName = "";
      await load();
      message = "Saved to the Steering Wheel presets folder.";
    } catch (reason) { message = String(reason); }
    finally { savingPreset = false; }
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <h1>Lighting Studio</h1>
      <p class="sub">Wheel LED zones, profiles, and colour preview</p>
    </div>
  </header>
  <RgbPanel ambient={false} />

  {#if loading}
    <p class="muted">Loading…</p>
  {:else}
    <div class="grid">
      <div class="card">
        <h3>Rig presets</h3>
        <div class="profiles">
          {#each profiles as p}
            <button
              class="profile"
              class:active={status?.active_profile === p.id}
              onclick={() => selectProfile(p.id)}
            >
              <div class="pname">{p.name}</div>
              <div class="pdesc">{p.description}</div>
              <div class="pmeta">Brightness {p.brightness}%</div>
            </button>
          {/each}
        </div>
      </div>

      <div class="card">
        <h3>Zones</h3>
        {#if status}
          {#each status.zones as z}
            <div class="zone">
              <span class="swatch" style="background:{z.colour}"></span>
              <div>
                <div class="zname">{z.name}</div>
                <div class="zmeta">LEDs {z.index_start}–{z.index_end} · {z.effect}</div>
              </div>
            </div>
          {/each}
        {/if}
      </div>

      <div class="card wide">
        <h3>Solid colour preview</h3>
        <div class="preview-row">
          <input type="color" aria-label="Preview colour" bind:value={previewColour} />
          <code>{previewColour}</code>
          <button class="btn" onclick={() => sendPreview()}>Preview on screen</button>
          <button class="btn primary" disabled={hardwarePreviewPending || !wheel?.wheel_connected} onclick={() => sendPreview(true)}>Preview on wheel</button>
          <button class="btn" disabled={hardwarePreviewPending || !wheel?.wheel_preview_active} onclick={stopPreview}>Stop wheel preview</button>
        </div>
        {#if renderedColour}
          <div class="led-strip" role="img" aria-label={`Ten LEDs previewing ${renderedColour}`}>
            {#each Array(10) as _}
              <span style:background={renderedColour}></span>
            {/each}
          </div>
        {/if}
        <p class="hint" role="status">
          {wheel?.wheel_preview_active ? "Live wheel preview running. Normal lighting resumes after five seconds." :
            wheel?.wheel_connected ? "Wheel connected and ready for preview." : "Enable wheel RGB and wait for the wheel to connect to preview on hardware."}
        </p>
        <form class="preview-row save-row" onsubmit={saveWheelLights}>
          <label>Preset name <input required maxlength="128" bind:value={presetName} /></label>
          <button class="btn" disabled={savingPreset || !presetName.trim()}>Save steering wheel lights</button>
        </form>
      </div>
    </div>

    {#if message}
      <p class="msg">{privacy.text(message)}</p>
    {/if}
  {/if}
</div>

<style>
  .page { padding: 28px 32px 48px; max-width: 1000px; }
  .page-header { display: flex; justify-content: space-between; align-items: flex-start; margin-bottom: 24px; }
  h1 { font-size: 24px; font-weight: 650; }
  .sub { color: var(--kmd-muted); margin-top: 4px; }
  .btn { padding: 8px 14px; border-radius: 8px; font-size: 13px; background: var(--kmd-raised); color: var(--kmd-text); }
  .led-strip { display: flex; gap: 6px; margin: 12px 0; }
  .led-strip span { width: 22px; height: 12px; border-radius: 4px; }
  .btn.primary { background: var(--kmd-accent); color: var(--kmd-canvas); }
  .muted { color: var(--kmd-muted); }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .card { background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); padding: 18px 20px; }
  .card.wide { grid-column: 1 / -1; }
  h3 { font-size: 12px; text-transform: uppercase; letter-spacing: 0.6px; color: var(--kmd-muted); margin-bottom: 12px; }
  .profiles { display: flex; flex-direction: column; gap: 8px; }
  .profile { text-align: left; padding: 12px; border-radius: 8px; border: 1px solid var(--kmd-stroke); background: transparent; }
  .profile:hover { background: var(--kmd-raised); }
  .profile.active { border-color: var(--kmd-accent); background: var(--kmd-selection); }
  .pname { font-weight: 600; }
  .pdesc, .pmeta, .zmeta { font-size: 12px; color: var(--kmd-muted); margin-top: 2px; }
  .zone { display: flex; gap: 12px; align-items: center; padding: 10px 0; border-bottom: 1px solid var(--kmd-stroke); }
  .zone:last-child { border-bottom: none; }
  .swatch { width: 28px; height: 28px; border-radius: 6px; border: 1px solid var(--kmd-stroke); }
  .zname { font-weight: 500; }
  .preview-row { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; }
  .preview-row input[type="color"] { width: 48px; height: 36px; border: none; background: none; cursor: pointer; }
  .save-row { margin-block:12px 0; flex-wrap:wrap; }
  .save-row input { color:var(--kmd-text); background:var(--kmd-navigation); border:1px solid var(--kmd-stroke); border-radius:7px; padding:7px; }
  .hint { font-size: 12.5px; color: var(--kmd-muted); }
  .msg { margin-top: 16px; font-size: 13px; color: var(--kmd-accent); }
</style>
