<script lang="ts">
  import Spinner from "../components/Spinner.svelte";
  import DeviceArt from "../components/DeviceArt.svelte";
  import DeviceSettings from "../components/DeviceSettings.svelte";
  import Equaliser from "../components/Equaliser.svelte";
  import ForceCurve from "../components/ForceCurve.svelte";
  import LiveWheel from "../components/LiveWheel.svelte";
  import PresetMenu, { type Preset } from "../components/PresetMenu.svelte";
  import Vibration from "../components/Vibration.svelte";
  import { baseTemperatures, type BaseHealth } from "../temperatures";
  import { every } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";
  import { keep, recall } from "../page-cache";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type ApplyStatus = { state: string; message: string };
  type Base = { id: string; name: string; model: string; port: string | null; kind: string; manufacturer: string };
  type Control = { key: string; label: string; min: number; max: number; unit: string; group: string };
  type Settings = { controls: Control[]; profile_id: string; profile_name: string; values: Record<string, number>; can_update: boolean };
  type Presets = {
    profiles: Preset[]; follow_game: boolean; deleted: number; active_by_category: Record<string, string>;
    assignments_by_category: Record<string, Record<string, string>>;
    followed: { id: string; game: string; reason: "binding" | "favourite" | "moza" } | null;
  };
  const REASONS = { binding: "your game binding", favourite: "your favourite", moza: "Moza Racing's preset" };

  const TABS = [["basic", "Basic"], ["curve", "Curve & equaliser"], ["effects", "Effects & damping"], ["vibration", "Vibration"], ["base", "Base settings"]] as const;
  // What the base itself accepts, where that is narrower than a preset can hold.
  const LIMITS: Record<string, [number, number]> = {
    maximumSteeringAngle: [90, 2700], maximumGameSteeringAngle: [90, 2700],
    maximumTorque: [50, 100], naturalInertiaV2: [100, 500],
  };
  const SOFT_STOP: [string, number][] = [["Soft", 56], ["Middle", 78], ["Hard", 100]];
  const RANGES = ["maximumSteeringAngle", "maximumGameSteeringAngle"];
  // Shown on the other tabs, from the preset.
  const IN_PRESET = /^(softStrength$|eq\d|curve|game)/;

  type Kept = { devices: Base[]; baseId: string; settings: Settings | null; presets: Presets | null; health: BaseHealth | null };
  const last = recall<Kept>("wheelbase");

  let devices = $state<Base[]>(last?.devices ?? []);
  let bases = $derived(devices.filter((item) => item.kind === "wheelbase"));
  let rim = $derived(devices.find((item) => item.kind === "wheel"));
  let baseId = $state(last?.baseId ?? "");
  let base = $derived(bases.find((item) => item.id === baseId) ?? bases[0]);
  let moza = $derived(base?.manufacturer === "MOZA");
  let settings = $state<Settings | null>(last?.settings ?? null);
  let presets = $state<Presets | null>(last?.presets ?? null);
  let values = $state<Record<string, number>>({ ...last?.settings?.values });
  let health = $state<BaseHealth | null>(last?.health ?? null);
  let hardware = $state<ApplyStatus | null>(null);
  let tab = $state<(typeof TABS)[number][0]>("basic");
  let linked = $state(localStorage.getItem("linkSteeringRange") !== "false");
  let saving = $state(false);
  let loading = $state(!last);
  let error = $state("");
  let message = $state("");
  let live = $state("");
  let name = $state("");
  let author = $state("");
  // The signed-in display name, or whatever was typed last time.
  let me = $state(localStorage.getItem("presetAuthor") ?? "");
  let account = $state("");
  let saveDialog: HTMLDialogElement;
  let modified = $derived(settings && Object.keys(values).some((key) => values[key] !== settings?.values[key]));
  // The base's own presets, plus whatever is selected so it never disappears.
  let listed = $derived(presets?.profiles.filter((profile) =>
    profile.category === "wheelbase" || profile.id === settings?.profile_id) ?? []);
  let temperatures = $derived(baseTemperatures(health));
  let followed = $derived(presets?.followed ?? null);

  $effect(() => keep<Kept>("wheelbase", { devices, baseId, settings, presets, health }));

  // What the base was last sent, so only real changes go to it.
  let sent: Record<string, number> | null = null;
  let timer = 0;
  let sending = false;

  $effect(() => {
    $state.snapshot(values);
    window.clearTimeout(timer);
    timer = window.setTimeout(push, 250);
  });

  async function push() {
    if (!sent || !moza || !base) return;
    if (sending || saving) { timer = window.setTimeout(push, 250); return; }
    const changed = Object.fromEntries(Object.entries($state.snapshot(values)).filter(([key, value]) => sent![key] !== value));
    if (!Object.keys(changed).length) return;
    sending = true; live = "Sending to the base…"; error = "";
    try {
      const skipped = await invoke<string[]>("set_wheelbase_live", { deviceId: base.id, values: changed });
      live = skipped.length ? `The base did not take: ${skipped.join(", ")}` : "On the base";
    } catch (reason) { error = String(reason); live = ""; }
    // A refused value is not retried until it is moved again.
    sent = { ...sent, ...changed };
    sending = false;
  }

  onMount(() => {
    void initialize();
    const stop = every(2500, () => { if (!saving && !loading && !saveDialog.open) void refresh(); });
    return () => { stop(); window.clearTimeout(timer); };
  });

  async function initialize() {
    try {
      devices = await invoke<Base[]>(last ? "list_devices" : "scan_devices");
      await refreshPresets();
      await load();
      health = await invoke<BaseHealth | null>("get_base_health");
    } catch (reason) { error = String(reason); }
    finally { loading = false; }
    try {
      account = (await invoke<{ name: string } | null>("account_profile"))?.name ?? "";
      me = account || me;
    } catch { /* Signed out or offline: the name can be typed. */ }
  }

  async function refresh() {
    try {
      hardware = await invoke<ApplyStatus>("get_wheelbase_apply_status");
      health = await invoke<BaseHealth | null>("get_base_health");
      const previous = base?.id;
      const wasActive = presets?.active_by_category.wheelbase;
      devices = await invoke<Base[]>("list_devices");
      await refreshPresets();
      if (previous !== base?.id) {
        message = modified ? "The connected base changed. Unsaved adjustments were cleared." : "";
        await load();
      } else if (wasActive !== presets?.active_by_category.wheelbase) {
        // Follow game switched presets: show what is on the base now.
        message = modified ? "Follow game switched presets. Unsaved adjustments were cleared." : "";
        await load();
      }
    } catch (reason) { error = String(reason); }
  }

  async function refreshPresets() {
    presets = await invoke<Presets>("get_presets", { deviceId: base?.id ?? "" });
  }

  const discard = () => !modified || window.confirm("Discard unsaved wheelbase settings?");

  async function load(profileId?: string) {
    error = ""; live = "";
    try {
      const result = await invoke<Settings>("get_wheelbase_settings", { profileId, deviceId: base?.id ?? "" });
      sent = { ...result.values };
      settings = result;
      values = { ...result.values };
    } catch (reason) { error = String(reason); }
  }

  async function selectBase(select: HTMLSelectElement) {
    if (!discard()) { select.value = base?.id ?? ""; return; }
    sent = null;
    baseId = select.value;
    await refreshPresets();
    await load();
  }

  async function run(work: () => Promise<void>) {
    saving = true; error = ""; message = "";
    try { await work(); }
    catch (reason) { error = String(reason); }
    finally { saving = false; }
  }

  function pick(profileId: string) {
    if (profileId === settings?.profile_id || !discard()) return;
    void run(async () => {
      await invoke("set_active_profile", { profileId });
      await load(profileId);
      await refreshPresets();
    });
  }

  function remove(preset: Preset) {
    const note = preset.automatic_import ? "You can restore Moza Racing presets later." : "This cannot be undone.";
    if (!window.confirm(`Delete the preset "${preset.name}"? ${note}`)) return;
    void run(async () => {
      await invoke("delete_preset", { id: preset.id });
      await refreshPresets();
      if (preset.id === settings?.profile_id) await load();
      message = `Deleted ${preset.name}.`;
    });
  }

  const restore = () => run(async () => {
    await invoke("restore_presets");
    await refreshPresets();
    message = "Deleted Moza Racing presets are back.";
  });

  const follow = (enabled: boolean) => run(async () => {
    await invoke("set_follow_game", { enabled });
    await refreshPresets();
    if (!modified) await load();
  });

  const centre = () => run(async () => {
    await invoke("center_wheelbase");
    message = "The wheel's current position is now straight ahead.";
  });

  async function rename(id: string, to: string, by: string) {
    await invoke("rename_preset", { id, name: to, author: by });
    await refreshPresets();
    if (settings?.profile_id === id) settings.profile_name = to.trim();
  }

  async function bind(id: string, games: string[]) {
    await invoke("set_preset_games", { id, games });
    await refreshPresets();
    if (!modified) await load();
  }

  async function save(newName?: string) {
    if (!settings) return;
    await run(async () => {
      const id = await invoke<string>("save_wheelbase_settings", {
        profileId: settings!.profile_id, newName, deviceId: base?.id ?? "", values: $state.snapshot(values), author: newName ? author.trim() : undefined,
      });
      await refreshPresets();
      await load(id);
      if (newName) localStorage.setItem("presetAuthor", author.trim());
      message = "Preset saved.";
    });
    if (saveDialog.open) saveDialog.close();
  }

  function set(key: string, value: number) {
    values[key] = value;
    if (linked && RANGES.includes(key)) for (const other of RANGES) values[other] = value;
  }

  function link(on: boolean) {
    linked = on;
    localStorage.setItem("linkSteeringRange", String(on));
    if (on) values.maximumGameSteeringAngle = values.maximumSteeringAngle;
  }

  const bounds = (control: Control) => LIMITS[control.key] ?? [control.min, control.max];
  const fill = (control: Control) => {
    const [low, high] = bounds(control);
    return `${Math.max(0, Math.min(1, (values[control.key] - low) / (high - low))) * 100}%`;
  };
  const groups = (names: string[]) => names.map((title) =>
    [title, settings?.controls.filter((control) => control.group === title) ?? []] as const);
</script>

{#snippet fields(names: string[])}
  <div class="panels">
    {#each groups(names) as [title, controls] (title)}
      <section class="panel">
        <h2>{title}</h2>
        {#each controls as control (control.key)}
          <div class="field">
            {#if control.key === "softLimitStrength"}
              <div class="setting">{control.label}
                <div class="quick">{#each SOFT_STOP as [label, value] (label)}<button aria-pressed={values[control.key] === value} onclick={() => set(control.key, value)}>{label}</button>{/each}</div>
              </div>
            {:else if control.max === 1}
              <label class="setting">{control.label}<input type="checkbox" checked={values[control.key] === 1} onchange={(event) => set(control.key, Number(event.currentTarget.checked))} /></label>
            {:else}
              <label class="setting" for={control.key}>{control.label}<output for={control.key}>{values[control.key]} {control.unit}</output></label>
              <input id={control.key} type="range" min={bounds(control)[0]} max={bounds(control)[1]} value={values[control.key]}
                oninput={(event) => set(control.key, Number(event.currentTarget.value))} style="--fill:{fill(control)}" />
              {#if control.key === "maximumSteeringAngle"}
                <div class="quick">{#each [360, 540, 720, 900, 1080, 1440, 1800, 2700] as angle (angle)}<button aria-pressed={values[control.key] === angle} onclick={() => set(control.key, angle)}>{angle}°</button>{/each}</div>
                <label class="setting link">Keep in-game range the same<input type="checkbox" checked={linked} onchange={(event) => link(event.currentTarget.checked)} /></label>
              {/if}
            {/if}
          </div>
        {/each}
      </section>
    {/each}
  </div>
{/snippet}

{#if saving}<Spinner floating label="Working…" />{/if}

<div class="page">
  {#if error}<p class="note error" role="alert">{privacy.text(error)}</p>{/if}
  {#if message}<p class="note success" role="status">{privacy.text(message)}</p>{/if}
  {#if hardware?.state === "failed"}<p class="note error" role="status">{hardware.message}</p>{/if}

  <div class="layout">
    <aside class="panel">
      <p class="section-label">Wheel base</p>
      <h1>{base?.name ?? "No wheelbase"}</h1>
      <p>{loading ? "Checking USB devices…" : base ? "Connected" + (base.port ? " · " + base.port : "") + (rim ? " · " + rim.name : "") : "Plug in a wheelbase"}</p>
      {#if bases.length > 1}
        <select aria-label="Connected base" value={base?.id} onchange={(event) => selectBase(event.currentTarget)}>
          {#each bases as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
        </select>
      {/if}
      <div class="art"><DeviceArt kind="wheelbase" name={base?.name ?? "Wheelbase"} away={!loading && !base} /></div>
      {#if base}<LiveWheel baseId={base.id} rimName={rim?.name} range={values.maximumSteeringAngle ?? null} />{/if}
      {#if moza}<button onclick={centre} disabled={saving}>Center wheel</button>{/if}
      {#if temperatures.length}
        <ul class="temps" aria-label="Base temperatures">
          {#each temperatures as reading (reading.label)}<li title={reading.info}><small>{reading.short}</small><b>{Math.round(reading.celsius)}°</b></li>{/each}
        </ul>
      {/if}
    </aside>

    {#if settings && presets}
      <div class="main" class:gone={!base} inert={!base}>
        <section class="toolbar" aria-label="Preset">
          <PresetMenu presets={listed} selected={settings.profile_id} active={presets.active_by_category.wheelbase}
            bindings={presets.assignments_by_category.wheelbase ?? {}}
            deleted={presets.deleted} busy={saving} deviceId={base?.id ?? ""} {me} {account} onPick={pick} onDelete={remove} onRestore={restore} onRename={rename} onBind={bind} />
          <label><input type="checkbox" checked={presets.follow_game} disabled={saving} onchange={(event) => follow(event.currentTarget.checked)} /> Follow game</label>
          <div class="actions">
            <small role="status">{live || (modified ? "Unsaved changes" : "Saved")}</small>
            {#if modified}<button onclick={() => values = { ...settings!.values }} disabled={saving}>Undo</button>{/if}
            {#if settings.can_update}<button onclick={() => save()} disabled={saving || !modified}>Save</button>{/if}
            <button class="primary" disabled={saving || !base} onclick={() => { name = ""; author = me; saveDialog.showModal(); }}>Save as new</button>
          </div>
          {#if followed}<p class="following" role="status">{followed.game} is running: using {followed.id === presets.active_by_category.wheelbase ? REASONS[followed.reason] : "the preset you picked"}.</p>{/if}
        </section>

        <nav aria-label="Settings">
          {#each TABS as [id, label] (id)}
            {#if moza || (id !== "vibration" && id !== "base")}<button aria-pressed={tab === id} onclick={() => tab = id}>{label}</button>{/if}
          {/each}
        </nav>

        {#if tab === "basic"}
          {@render fields(["Steering", "Force feedback"])}
        {:else if tab === "curve"}
          <div class="panels">
            <section class="panel">
              <h2>Force feedback curve</h2>
              <ForceCurve bind:values />
              <p class="hint">Drag a point, or select it and use the arrow keys.</p>
            </section>
            <section class="panel">
              <h2>Equaliser</h2>
              <Equaliser bind:values />
              <p class="hint">The dashed line is 100%, which leaves a band as the game sends it.</p>
              <button onclick={() => [100, 100, 100, 100, 100, 0].forEach((value, index) => values[`equalizerGain${index + 1}`] = value)}>Reset equaliser</button>
            </section>
          </div>
        {:else if tab === "effects"}
          {@render fields(["Game effects", "Mechanical effects"])}
        {:else if tab === "vibration"}
          <Vibration />
        {:else if base}
          <p class="hint">These are kept on the base itself, not in presets.</p>
          {#key base.id}<DeviceSettings id={base.id} auto skip={IN_PRESET} />{/key}
        {/if}
      </div>
    {:else if loading}<Spinner label="Loading preset settings…" />{/if}
  </div>
</div>

<dialog bind:this={saveDialog} aria-labelledby="save-title">
  <form onsubmit={(event) => { event.preventDefault(); void save(name); }}>
    <h2 id="save-title">Save wheelbase preset</h2>
    <label>Preset name <input required maxlength="128" bind:value={name} /></label>
    <label>Author <input required maxlength="64" placeholder="Your name" bind:value={author} /></label>
    <div class="actions">
      <button type="button" onclick={() => saveDialog.close()} disabled={saving}>Cancel</button>
      <button class="primary" disabled={saving || !name.trim() || !author.trim()}>Save</button>
    </div>
  </form>
</dialog>

<style>
  .page { width: 100%; max-width: 1600px; margin: 0 auto; }
  p { color: var(--kmd-muted); }
  .section-label { color: var(--kmd-accent); font-weight: 600; }
  .layout { display: grid; grid-template-columns: 300px minmax(0, 1fr); gap: 16px; align-items: start; }
  aside { display: grid; justify-items: center; gap: 10px; text-align: center; position: sticky; top: 0; }
  aside h1 { font-size: 22px; }
  aside p { font-size: 12px; }
  .art { width: 170px; aspect-ratio: 4 / 3; }
  .temps { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; list-style: none; margin: 0; padding: 0; width: 100%; }
  .temps li { display: grid; justify-items: center; padding: 6px; border: 1px solid var(--kmd-stroke); border-radius: 8px; }
  .main.gone { opacity: 0.35; filter: grayscale(1); }
  .main { display: grid; gap: 14px; min-width: 0; }
  .toolbar, .actions { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; }
  .toolbar { justify-content: space-between; background: var(--kmd-surface); padding: 12px 16px; border: 1px solid var(--kmd-stroke); border-radius: 12px; }
  h2 { font-size: 15px; }
  .following { flex-basis: 100%; margin: 0; font-size: 12px; color: var(--kmd-live); }
  small { color: var(--kmd-muted); font-size: 11px; }
  label { display: flex; align-items: center; gap: 8px; }
  nav { display: flex; flex-wrap: wrap; gap: 6px; border-bottom: 1px solid var(--kmd-stroke); padding-bottom: 8px; }
  nav button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .panels { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); gap: 14px; align-items: start; }
  .panel { border: 1px solid var(--kmd-stroke); border-radius: 12px; background: var(--kmd-surface); padding: 16px; min-width: 0; }
  .panel h2 { margin-bottom: 8px; }
  .field { display: grid; gap: 7px; padding: 10px 0; border-top: 1px solid var(--kmd-stroke); }
  .setting { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .link { font-size: 13px; color: var(--kmd-muted); }
  output { color: var(--kmd-accent); font-family: var(--font-numeric); white-space: nowrap; }
  input[type="range"] { width: 100%; }
  .quick { display: flex; flex-wrap: wrap; gap: 5px; }
  .quick button { padding: 4px 8px; font-size: 12px; }
  .quick button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .hint { font-size: 12px; margin: 8px 0; }
  .note { margin-bottom: 10px; }
  .success { color: var(--kmd-live); }
  .error { color: var(--kmd-warning); }
  dialog { margin: auto; border: 1px solid var(--kmd-stroke); padding: 22px; border-radius: 12px; background: var(--kmd-surface); color: var(--kmd-text); }
  dialog::backdrop { background: #090c16ba; }
  form { display: grid; gap: 16px; }
  form .actions { justify-content: end; }
  @media (max-width: 1000px) {
    .layout { grid-template-columns: 1fr; }
    aside { position: static; }
  }
</style>
