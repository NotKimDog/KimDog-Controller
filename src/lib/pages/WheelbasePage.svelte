<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import RigIllustration from "../components/RigIllustration.svelte";

  type ApplyStatus = { state: string; message: string };
  let hardware = $state<ApplyStatus | null>(null);
  type Base = { id: string; model: string; port: string | null; kind: string };
  type Control = { key: string; label: string; min: number; max: number; unit: string; group: string };
  type Settings = { controls: Control[]; profile_id: string; profile_name: string; values: Record<string, number>; can_update: boolean };
  type Presets = { profiles: { id: string; name: string; category: string }[]; follow_game: boolean };
  let bases = $state<Base[]>([]);
  let baseId = $state("");
  let base = $derived(bases.find((item) => item.id === baseId) ?? bases[0]);
  let settings = $state<Settings | null>(null);
  let presets = $state<Presets | null>(null);
  let values = $state<Record<string, number>>({});
  let saving = $state(false);
  let loading = $state(true);
  let error = $state("");
  let message = $state("");
  let name = $state("");
  let saveDialog: HTMLDialogElement;
  let modified = $derived(settings && Object.keys(values).some((key) => values[key] !== settings?.values[key]));

  onMount(() => {
    void initialize();
    const interval = window.setInterval(() => {
      if (!saving && !loading && !saveDialog.open) void refreshConnectedBase();
    }, 2500);
    return () => window.clearInterval(interval);
  });

  async function initialize() {
    try {
      const devices = await invoke<Base[]>("scan_devices");
      bases = devices.filter((item) => item.kind === "wheelbase");
      await refreshPresets();
      await load();
    } catch (reason) { error = String(reason); }
    finally { loading = false; }
  }

  async function refreshConnectedBase() {
    try {
      hardware = await invoke<ApplyStatus>("get_wheelbase_apply_status");
      const previous = base?.id;
      bases = (await invoke<Base[]>("list_devices")).filter((item) => item.kind === "wheelbase");
      await refreshPresets();
      if (previous !== base?.id) {
        message = modified ? "The connected base changed. Unsaved adjustments were cleared." : "";
        await load();
      }
    } catch (reason) { error = String(reason); }
  }

  async function refreshPresets() {
    presets = await invoke<Presets>("get_presets", { deviceId: base?.id ?? "" });
  }

  async function selectBase(select: HTMLSelectElement) {
    if (modified && !window.confirm("Discard unsaved wheelbase settings?")) {
      select.value = base?.id ?? "";
      return;
    }
    baseId = select.value;
    await refreshPresets();
    await load();
  }

  async function load(profileId?: string) {
    error = "";
    try {
      const result = await invoke<Settings>("get_wheelbase_settings", { profileId, deviceId: base?.id ?? "" });
      settings = result;
      values = { ...result.values };
    } catch (reason) { error = String(reason); }
  }

  async function selectPreset(select: HTMLSelectElement) {
    if (modified && !window.confirm("Discard unsaved wheelbase settings?")) {
      select.value = settings?.profile_id ?? "";
      return;
    }
    message = "";
    const profileId = select.value;
    try {
      await invoke("set_active_profile", { profileId });
      await load(profileId);
    } catch (reason) {
      select.value = settings?.profile_id ?? "";
      error = String(reason);
    }
  }

  async function follow(enabled: boolean) {
    if (!presets) return;
    error = "";
    try {
      await invoke("set_follow_game", { enabled });
      presets.follow_game = enabled;
      if (!modified) await load();
    } catch (reason) {
      error = String(reason);
      await refreshPresets();
    }
  }

  async function save(newName?: string) {
    if (!settings) return;
    saving = true;
    error = "";
    message = "";
    try {
      const id = await invoke<string>("save_wheelbase_settings", {
        profileId: settings.profile_id, newName, deviceId: base?.id ?? "", values: $state.snapshot(values),
      });
      await refreshPresets();
      await load(id);
      if (saveDialog.open) saveDialog.close();
      message = "Saved to the Wheel Base presets folder.";
    } catch (reason) {
      error = String(reason);
      if (saveDialog.open) saveDialog.close();
    } finally { saving = false; }
  }
</script>

<div class="page">
  <header>
    <div>
      <p class="section-label">Wheelbase settings</p>
      <h1>{base?.model ?? "Wheelbase"}</h1>
      <p>{loading ? "Checking USB devices…" : base ? "USB connected" + (base.port ? " · " + base.port : "") : "No USB wheelbase detected"}</p>
    </div>
    {#if bases.length > 1}
      <label>Connected base
        <select value={base?.id} onchange={(event) => selectBase(event.currentTarget)}>
          {#each bases as item (item.id)}<option value={item.id}>{item.model}{item.port ? " · " + item.port : ""}</option>{/each}
        </select>
      </label>
    {/if}
  </header>
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if settings && presets}
    <section class="toolbar" aria-label="Wheelbase preset">
      <label>Preset
        <select value={settings.profile_id} disabled={saving} onchange={(event) => selectPreset(event.currentTarget)}>
          {#each presets.profiles.filter((profile) => profile.category === "wheelbase" || profile.id === settings?.profile_id) as profile (profile.id)}
            <option value={profile.id}>{profile.name}</option>
          {/each}
        </select>
      </label>
      <label><input type="checkbox" checked={presets.follow_game} disabled={saving} onchange={(event) => follow(event.currentTarget.checked)} /> Follow game</label>
      <div class="actions">
        {#if settings.can_update}<button class="btn" onclick={() => save()} disabled={saving || !modified}>Save changes</button>{/if}
        <button class="btn primary" disabled={saving || !base} onclick={() => { name = ""; saveDialog.showModal(); }}>Save as new preset</button>
      </div>
    </section>
    <p class="hint">Changes apply when you save an active wheelbase preset or select one to use.</p>
    {#if hardware?.message}<p class="apply" class:error={hardware.state === "failed"} role="status">{hardware.message}</p>{/if}
    {#if message}<p class="success" role="status">{privacy.text(message)}</p>{/if}
    <div class="panels">
      {#each ["Steering", "Force feedback", "Mechanical effects"] as group}
        <section class="panel" class:steering={group === "Steering"}>
          <h2>{group}</h2>
          {#if group === "Steering"}<RigIllustration kind="wheel" />{/if}
          {#each settings.controls.filter((control) => control.group === group) as control (control.key)}
            <div class="field">
              {#if control.max === 1}
                <label class="switch">{control.label}<input type="checkbox" checked={values[control.key] === 1} onchange={(event) => values[control.key] = Number(event.currentTarget.checked)} /></label>
              {:else}
                <label class="setting" for={control.key}>{control.label}<output for={control.key}>{values[control.key]} {control.unit}</output></label>
                <input id={control.key} type="range" min={control.min} max={control.max} bind:value={values[control.key]} />
                {#if control.key === "maximumSteeringAngle"}
                  <div class="quick">{#each [360, 540, 720, 900, 1080, 1440, 1800, 2700] as angle}<button aria-pressed={values[control.key] === angle} onclick={() => values[control.key] = angle}>{angle}°</button>{/each}</div>
                {/if}
              {/if}
            </div>
          {/each}
        </section>
      {/each}
    </div>
  {:else if loading}<p>Loading preset settings…</p>{/if}
</div>

<dialog bind:this={saveDialog} aria-labelledby="save-title">
  <form onsubmit={(event) => { event.preventDefault(); void save(name); }}>
    <h2 id="save-title">Save wheelbase preset</h2>
    <label>Preset name <input required maxlength="128" bind:value={name} /></label>
    <div class="actions">
      <button type="button" class="btn" onclick={() => saveDialog.close()} disabled={saving}>Cancel</button>
      <button class="btn primary" disabled={saving || !name.trim()}>Save</button>
    </div>
  </form>
</dialog>

<style>
  .page { padding: clamp(20px, 3vw, 44px); max-width:1600px; margin-inline:auto; }
  header, .toolbar, .actions { display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:12px; }
  header { padding-bottom:20px; }
  h1 { font-size:32px; margin:3px 0; }
  h2 { font-size:17px; }
  p { color:var(--kmd-muted); }
  .section-label { color:var(--kmd-accent); font-weight:600; }
  .toolbar { background:var(--kmd-surface); padding:13px 16px; border:1px solid var(--kmd-stroke); border-radius:12px; }
  label { display:flex; align-items:center; gap:8px; }
  .btn, select, input:not([type]) { padding:7px 12px; border:1px solid var(--kmd-stroke); border-radius:7px; background:var(--kmd-raised); color:var(--kmd-text); }
  .primary { background:var(--kmd-accent); color:var(--kmd-canvas); font-weight:600; }
  .hint { margin:10px 0 16px; font-size:12px; }
  .apply { margin-bottom:12px; }
  .success { color:var(--kmd-live); margin-bottom:12px; }
  .error { color:var(--kmd-warning); margin-bottom:12px; }
  .panels { display:grid; grid-template-columns:minmax(220px,.85fr) minmax(250px,1fr) minmax(250px,1fr); align-items:start; gap:15px; }
  .panel { border:1px solid var(--kmd-stroke); border-radius:14px; background:var(--kmd-surface); padding:17px; min-width:0; }
  .steering { background:linear-gradient(155deg,#24243b,var(--kmd-surface) 75%); }
  .field { display:grid; gap:7px; padding:12px 0; border-top:1px solid var(--kmd-stroke); margin-top:5px; }
  .setting, .switch { justify-content:space-between; }
  output { color:var(--kmd-accent); background:var(--kmd-navigation); padding:3px 6px; border-radius:5px; white-space:nowrap; }
  input[type="range"] { width:100%; }
  input { accent-color:var(--kmd-accent); }
  .quick { display:flex; flex-wrap:wrap; gap:5px; }
  .quick button { padding:4px 7px; border-radius:5px; background:var(--kmd-raised); }
  .quick button[aria-pressed="true"] { color:var(--kmd-accent); outline:1px solid var(--kmd-accent); }
  button:disabled { opacity:.55; }
  dialog { margin:auto; border:1px solid var(--kmd-stroke); padding:22px; border-radius:12px; background:var(--kmd-surface); color:var(--kmd-text); }
  dialog::backdrop { background:#090c16ba; }
  form { display:grid; gap:16px; }
  form .actions { justify-content:end; }
  @media (max-width:1100px) { .panels { grid-template-columns:repeat(2,minmax(0, 1fr)); } .steering { grid-column:1 / -1; } }
  @media (max-width:670px) { .panels { grid-template-columns:1fr; } }
</style>
