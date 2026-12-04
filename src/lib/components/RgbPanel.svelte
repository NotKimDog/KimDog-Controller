<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  type Settings = {
    enabled:boolean;follow_rig_preset:boolean;effect:string;primary:string;secondary:string;brightness:number;speed:number;intensity:number;trail:number;
    reverse:boolean;repeat:boolean;startup:string;synchronize_startup:boolean;startup_primary:string;startup_secondary:string;startup_speed:number;
    startup_brightness:number;startup_sequence:string;telemetry:boolean;max_rpm:number;redline_flash:boolean;redline_percent:number;idle_rpm:number;indicators:boolean;devices:string;auto_connect_lights:boolean;indicator_colour:string;indicator_brightness:number;indicator_priority:boolean;redline_colour:string;wheel_palette:string[];palette_in_standby:boolean;palette_in_telemetry:boolean;
  };
  type View = {settings:Settings;effects:string[];startup:string[];status:string};
  let { ambient, hardwareAvailable = true }: { ambient: boolean; hardwareAvailable?: boolean } = $props();
  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let profiles = $state<{ id:string; name:string; settings:Settings }[]>([]);
  let presetId = $state("");
  let presetName = $state("");
  let pixels = $state<number[][]>([]);
  let error = $state("");
  let message = $state("");
  let saving = $state(false);
  let playing = $state(true);
  let previewVersion = 0;
  let bootStart = $state<number | null>(null);
  let ambientPreviewCount = $state<number | undefined>(6);
  let previewRpm = $state<number | null>(null);
  let previewStart = 0;
  let pending = false;
  let tab = $state("Standby");
  const tabs = $derived(["Standby", "Startup", "RPM & limiter", "Indicators", "LED colours", ...(ambient ? ["Bluetooth devices"] : [])]);

  onMount(() => {
    previewStart = performance.now();
    void load();
    void loadProfiles();
    const statusTimer = window.setInterval(load, 1500);
    const previewTimer = window.setInterval(preview, 100);
    return () => { window.clearInterval(statusTimer); window.clearInterval(previewTimer); };
  });

  async function load() {
    try { view = await invoke<View>("get_rgb",{ambient}); draft ??= {...view.settings}; }
    catch (reason) { error = String(reason); }
  }

  async function preview() {
    if (!draft || pending || !playing) return;
    pending = true;
    const now = performance.now();
    try {
      const version = previewVersion;
      const frame = await invoke<number[][]>("preview_rgb", {settings: $state.snapshot(draft), boot: bootStart !== null,
        seconds: (now-(bootStart ?? previewStart))/1000, ambient,
        count: ambient ? Math.min(32, Math.max(1, Math.round(ambientPreviewCount ?? 6))) : 10, previewRpm});
      if (playing && version === previewVersion) pixels = frame;
    } catch (reason) { error = String(reason); }
    finally { pending = false; }
  }

  async function loadProfiles() {
    try { profiles = await invoke("list_rgb_profiles", {ambient}); }
    catch (reason) { error = String(reason); }
  }

  function pickProfile(id: string) {
    presetId = id;
    const profile = profiles.find((item) => item.id === id);
    presetName = profile?.name ?? "";
    if (profile && draft) {
      draft = {
        ...structuredClone($state.snapshot(profile.settings)),
        enabled: draft.enabled,
        devices: draft.devices,
        auto_connect_lights: draft.auto_connect_lights,
        follow_rig_preset: draft.follow_rig_preset,
      };
      resetPreview();
    }
  }

  function resetPreview() {
    previewVersion += 1;
    playing = true;
    previewRpm = null;
    bootStart = null;
    previewStart = performance.now();
  }

  async function reloadSaved() {
    if (saving) return;
    saving = true;
    error = "";
    message = "";
    try {
      const saved = await invoke<View>("get_rgb", { ambient });
      view = saved;
      draft = saved.settings;
      presetId = "";
      presetName = "";
      resetPreview();
      message = "Reloaded saved lighting settings.";
    } catch (reason) {
      error = String(reason);
    } finally { saving = false; }
  }

  async function saveProfile(copy = false) {
    if (!draft || !presetName.trim() || saving) return;
    error = "";
    message = "";
    saving = true;
    try {
      presetId = await invoke<string>("save_rgb_profile", {ambient, id:copy ? null : presetId || null, name:presetName, settings:$state.snapshot(draft)});
      await loadProfiles();
      message = ambient ? "Saved the preset in Lighting." : "Saved the preset in Steering Wheel.";
    } catch (reason) { error = String(reason); }
    finally { saving = false; }
  }

  async function save(replay: boolean, usePreset = false) {
    if (!draft || saving || (replay && !hardwareAvailable)) return;
    error = "";
    message = "";
    saving = true;
    try {
      const settings = $state.snapshot(draft);
      if (usePreset) settings.follow_rig_preset = false;
      await invoke("save_rgb", { settings, ambient, replay });
      draft.follow_rig_preset = settings.follow_rig_preset;
      await load();
      message = replay ? "Saved and queued startup on connected lights." :
        usePreset ? "Preset applied to lighting settings." : "Lighting settings saved.";
    } catch (reason) { error = String(reason); }
    finally { saving = false; }
  }
</script>

<div class="panel">
  {#if view && draft}
    <div class="top">
      <label><input type="checkbox" bind:checked={draft.enabled} disabled={!hardwareAvailable} /> Send RGB to hardware</label>
      <span role="status">{hardwareAvailable ? view.status : "Bluetooth RGB output is available on Windows. Effects can still be edited and previewed."}</span>
    </div>
    <label><input type="checkbox" bind:checked={draft.follow_rig_preset} />
      Follow the active rig preset’s {ambient ? "ambient lighting" : "wheel colours"}
    </label>
    <div class="preset-row">
      <label>RGB preset
        <select value={presetId} onchange={(event)=>pickProfile(event.currentTarget.value)}>
          <option value="">New preset</option>
          {#each profiles as profile (profile.id)}<option value={profile.id}>{profile.name}</option>{/each}
        </select>
      </label>
      <label>Preset name <input maxlength="128" bind:value={presetName} /></label>
      <button onclick={() => saveProfile()} disabled={saving || !presetName.trim()}>{presetId ? "Update preset" : "Save preset"}</button>
      {#if presetId}
        <button onclick={() => saveProfile(true)} disabled={saving || !presetName.trim()}>Save as copy</button>
        <button onclick={() => save(false, true)} disabled={saving}>Apply preset settings</button>
      {/if}
    </div>
    <div class="top">
      <span>On-screen preview</span>
      {#if ambient}
        <label>Preview lights <input type="number" min="1" max="32" step="1" bind:value={ambientPreviewCount}
          oninput={() => previewVersion += 1} /></label>
      {/if}
      <button onclick={() => {
        if (playing) { previewVersion += 1; playing = false; } else { resetPreview(); }
      }}>{playing ? "Pause preview" : "Resume preview"}</button>
    </div>
    <div class="strip" aria-label="RGB preview">
      {#each pixels as pixel}<span style:background={`rgb(${pixel.join(",")})`}></span>{/each}
    </div>
    <nav aria-label="Lighting sections" class="tab-bar">
      {#each tabs as name}<button class:chosen={tab === name} aria-pressed={tab === name} onclick={() => { tab = name; previewVersion += 1; previewRpm = null; bootStart = null; }}>{name}</button>{/each}
    </nav>
    <div class="grid">
      {#if tab === "Standby"}
      <fieldset>
        <legend>Standby</legend>
        <label>Effect <select bind:value={draft.effect}>{#each view.effects as effect}<option value={effect}>{effect}</option>{/each}</select></label>
        <label>Primary <input type="color" bind:value={draft.primary} /></label>
        <label>Secondary <input type="color" bind:value={draft.secondary} /></label>
        <label>Brightness <input type="range" min="0" max="100" bind:value={draft.brightness} /><span>{draft.brightness}%</span></label>
        <label>Speed <input type="range" min=".1" max="5" step=".1" bind:value={draft.speed}/><span>{draft.speed.toFixed(1)}×</span></label>
        <label>Intensity <input type="range" min="0" max="1" step=".05" bind:value={draft.intensity}/></label>
        <label>Trail <input type="number" min="1" max="10" bind:value={draft.trail}/></label>
        <label><input type="checkbox" bind:checked={draft.reverse}/> Reverse</label>
        <label><input type="checkbox" bind:checked={draft.repeat}/> Repeat</label>
        <button onclick={resetPreview}>Preview standby</button>
      </fieldset>
      {:else if tab === "Startup"}
      <fieldset>
        <legend>Startup animation</legend>
        <label>Animation <select bind:value={draft.startup}>{#each view.startup as name}<option value={name}>{name}</option>{/each}</select></label>
        <label>Primary <input type="color" bind:value={draft.startup_primary} /></label>
        <label>Secondary <input type="color" bind:value={draft.startup_secondary} /></label>
        <label>Brightness <input type="range" min="0" max="100" bind:value={draft.startup_brightness}/><span>{draft.startup_brightness}%</span></label>
        <label>Speed <input type="range" min=".1" max="5" step=".1" bind:value={draft.startup_speed}/></label>
        {#if draft.startup === "Custom Startup Sequence"}<label>Sequence <textarea rows="3" bind:value={draft.startup_sequence} aria-label="Custom startup sequence"></textarea></label>{/if}
        {#if ambient}<label><input type="checkbox" bind:checked={draft.synchronize_startup}/> Synchronize with wheel startup</label>{/if}
        <button onclick={() => { resetPreview(); bootStart = performance.now(); }}>Preview startup</button>
        <button onclick={() => save(true)} disabled={saving || !draft.enabled || !hardwareAvailable}>Save and play on hardware</button>
        {#if hardwareAvailable && !draft.enabled}<small>Enable hardware RGB output to play the animation on your lights.</small>{/if}
      </fieldset>
      {:else if tab === "RPM & limiter"}
      <fieldset>
        <legend>RPM and redline</legend>
        <label><input type="checkbox" bind:checked={draft.telemetry}/> Switch to telemetry in supported games</label>
        <label>Idle RPM <input type="number" min="0" max="49999" bind:value={draft.idle_rpm}/></label>
        <label>Fallback maximum RPM <input type="number" min="500" max="50000" bind:value={draft.max_rpm}/></label>
        <label><input type="checkbox" bind:checked={draft.redline_flash}/> Flash red at redline</label>
        {#if draft.redline_flash}
          <label>Flash colour <input type="color" bind:value={draft.redline_colour}/></label>
          <label>Flash threshold <input type="number" min="1" max="100" bind:value={draft.redline_percent}/> %</label>
          <small>Percentage of live engine max RPM. Uses the fallback if the game omits it.</small>
          <button disabled={!draft.telemetry} onclick={() => {
            if (!draft) return;
            resetPreview();
            previewRpm = Math.ceil(draft.max_rpm * draft.redline_percent / 100);
            previewStart = performance.now();
          }}>Preview redline flash</button>
          {#if !draft.telemetry}<small>Enable telemetry to preview the redline flash.</small>{/if}
        {/if}

      </fieldset>
      {:else if tab === "Indicators"}
      <fieldset>
        <legend>Game-synced indicators</legend>
        <label><input type="checkbox" bind:checked={draft.indicators}/> Show game turn indicators</label>
        <label>Indicator colour <input type="color" bind:value={draft.indicator_colour}/></label>
        <label>Indicator brightness <input type="range" min="0" max="100" bind:value={draft.indicator_brightness}/><span>{draft.indicator_brightness}%</span></label>
        <label><input type="checkbox" bind:checked={draft.indicator_priority}/> Indicators take priority over RPM and redline</label>
        <small>ATS and ETS2 provide live indicator timing. {ambient ? "Priority keeps the strip dark between flashes." : "Priority reserves the signalling side. The other side still shows RPM."}</small>
      </fieldset>
      {:else if tab === "Bluetooth devices"}
      <fieldset>
        <legend>Bluetooth devices</legend>
          <label><input type="checkbox" bind:checked={draft.auto_connect_lights} disabled={!hardwareAvailable}/> Auto-connect compatible Bluetooth lights</label>
          <label>Extra Bluetooth addresses
            <textarea rows="3" bind:value={draft.devices} disabled={!hardwareAvailable} placeholder="AA:BB:CC:DD:EE:FF"></textarea>
          </label>
      </fieldset>
      {:else}
      <fieldset>
        <legend>Individual LED colours</legend>
        <div class="palette">{#each draft.wheel_palette as _, index}<label>LED {index + 1}<input type="color" bind:value={draft.wheel_palette[index]} /></label>{/each}</div>
        <label><input type="checkbox" bind:checked={draft.palette_in_standby}/> Use palette in Static standby</label>
        <label><input type="checkbox" bind:checked={draft.palette_in_telemetry}/> Use palette for the live RPM bar</label>
      </fieldset>
      {/if}
    </div>
    <div class="preset-row">
      <button class="primary" onclick={() => save(false)} disabled={saving}>Save RGB settings</button>
      <button onclick={reloadSaved} disabled={saving}>Discard edits and reload</button>
    </div>
    {#if message}<p role="status">{message}</p>{/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
<style>
  .panel { margin-block:16px;display:grid;gap:12px;background:var(--kmd-surface);border:1px solid var(--kmd-stroke);border-radius:var(--radius);padding:16px }
  .preset-row {display:flex;align-items:center;flex-wrap:wrap;gap:12px} .preset-row select {max-width:220px}
  .top {display:flex;justify-content:space-between;gap:8px;flex-wrap:wrap;color:var(--kmd-muted)}
  .tab-bar,.palette {display:flex;flex-wrap:wrap;gap:8px}
  .tab-bar .chosen {border-color:var(--kmd-accent);color:var(--kmd-accent)}
  .grid {display:grid;grid-template-columns:repeat(auto-fit,minmax(195px,1fr));gap:10px}
  fieldset {border:1px solid var(--kmd-stroke);border-radius:9px;min-width:0;display:grid;align-content:start;padding:10px;gap:9px}
  legend {padding-inline:5px;color:var(--kmd-accent);font-weight:600}
  label {display:flex;align-items:center;justify-content:space-between;gap:6px}
  input,select,textarea,button {accent-color:var(--kmd-accent)}
  input[type=range] {width:min(95px,46%)}
  input[type=number] {width:72px}
  textarea {width:55%;resize:vertical}
  input,select,textarea,button {background:var(--kmd-raised);color:var(--kmd-text);border:1px solid var(--kmd-stroke);border-radius:6px;padding:5px;font:inherit}
  select {max-width:65%}
  .strip {display:grid;grid-auto-columns:1fr;grid-auto-flow:column;gap:5px}
  .strip span {height:15px;border-radius:5px;border:1px solid var(--kmd-stroke)}
  .primary {justify-self:start;padding:8px 12px;background:var(--kmd-accent);color:var(--kmd-canvas);font-weight:600}
  .error {color:var(--kmd-warning)}
</style>
